use super::*;

pub(super) const TRAY_MESSAGE: u32 = 0x8003;
pub(super) const OPEN_MESSAGE: u32 = 0x8004;
static mut TASKBAR_CREATED: u32 = 0;
static mut TRAY_ADDED: bool = false;
pub(super) static mut TRAY_HIDDEN: bool = false;
static mut VERSION4: bool = false;
static mut INSTANCE: H = 0;

#[repr(C)]
struct NotifyIcon {
    size: u32,
    hwnd: H,
    id: u32,
    flags: u32,
    callback: u32,
    icon: H,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    title: [u16; 64],
    info_flags: u32,
    guid: [u8; 16],
    balloon_icon: H,
}
const _: [(); 976] = [(); size_of::<NotifyIcon>()];

#[cfg(not(test))]
#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIcon) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(security: *mut u8, owner: i32, name: *const u16) -> H;
    fn GetLastError() -> u32;
    fn Sleep(ms: u32);
}
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, name: *const u16) -> H;
    fn RegisterWindowMessageW(text: *const u16) -> u32;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: W, text: *const u16) -> i32;
    fn SetMenuDefaultItem(menu: H, id: u32, by_position: u32) -> i32;
    fn TrackPopupMenu(
        menu: H,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: H,
        rect: *const Rect,
    ) -> i32;
    fn DestroyMenu(menu: H) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn GetWindowThreadProcessId(hwnd: H, pid: *mut u32) -> u32;
    fn AllowSetForegroundWindow(pid: u32) -> i32;
    fn MessageBoxW(hwnd: H, text: *const u16, title: *const u16, flags: u32) -> i32;
}

// A session-local kernel object prevents two portable copies from competing
// for the same hooks and shortcuts. An ordinary second launch requests Open.
pub(super) unsafe fn single_instance(startup: bool) -> bool {
    INSTANCE = CreateMutexW(null_mut(), 0, w!("Local\\MacroTask.SingleInstance.9C547F"));
    let error = GetLastError();
    if INSTANCE == 0 {
        if !startup {
            MessageBoxW(
                0,
                w!("Could not establish single instance."),
                w!("MacroTask"),
                0x10,
            );
        }
        return false;
    }
    if error == 183 {
        if !startup {
            for _ in 0..20 {
                let h = FindWindowW(w!("MacroTaskWindow"), null());
                if h != 0 {
                    let mut pid = 0;
                    GetWindowThreadProcessId(h, &mut pid);
                    AllowSetForegroundWindow(pid);
                    PostMessageW(h, OPEN_MESSAGE, 0, 0);
                    break;
                }
                Sleep(50);
            }
        }
        CloseHandle(INSTANCE);
        INSTANCE = 0;
        false
    } else {
        true
    }
}

pub(super) unsafe fn init_tray() {
    TASKBAR_CREATED = RegisterWindowMessageW(w!("TaskbarCreated"));
}
unsafe fn icon_data() -> NotifyIcon {
    let mut data: NotifyIcon = core::mem::zeroed();
    data.size = size_of::<NotifyIcon>() as u32;
    data.hwnd = MAIN;
    data.id = 1;
    data
}
unsafe fn add_icon() -> bool {
    if TRAY_ADDED {
        return true;
    }
    let mut data = icon_data();
    data.flags = 0x87; // message, icon, tip, show standard tip in version 4
    data.callback = TRAY_MESSAGE;
    #[cfg(not(test))]
    {
        data.icon = LoadIconW(INST, 101usize as *const u16);
    }
    #[cfg(test)]
    {
        data.icon = 1;
    }
    data.tip[..9].copy_from_slice(&wide::<9>(b"MacroTask"));
    if data.icon == 0 || Shell_NotifyIconW(0, &mut data) == 0 {
        return false;
    }
    TRAY_ADDED = true;
    data.version = 4;
    VERSION4 = Shell_NotifyIconW(4, &mut data) != 0;
    true
}
pub(super) unsafe fn remove_icon() {
    if TRAY_ADDED {
        Shell_NotifyIconW(2, &mut icon_data());
        TRAY_ADDED = false;
    }
}
pub(super) unsafe fn stop_automation() {
    if MODE == 1 {
        end_record();
        complete_recording();
    }
    if MODE == 2 {
        finish_play(null());
    }
    close_builder();
    close_editor();
    close_clicker();
    close_settings();
}
pub(super) unsafe fn hide_to_tray() -> bool {
    TRAY_HIDDEN = true;
    stop_automation();
    if !add_icon() {
        TRAY_HIDDEN = false;
        status(w!("Tray unavailable - window kept open"));
        return false;
    }
    unregister_shortcuts();
    release_hooks();
    // Drop queued shortcut messages that preceded the hide.
    let mut msg: Msg = core::mem::zeroed();
    while PeekMessageW(&mut msg, MAIN, 0x312, 0x312, 1) != 0 {}
    ShowWindow(MAIN, 0);
    true
}
pub(super) unsafe fn startup_hide() -> bool {
    // Explorer may still be initializing at sign-in. A short bounded retry
    // on the startup-only path avoids hiding without a reachable tray icon.
    for attempt in 0..5 {
        if hide_to_tray() {
            return true;
        }
        if attempt < 4 {
            Sleep(250);
        }
    }
    false
}
pub(super) unsafe fn restore_window() {
    if TRAY_HIDDEN {
        TRAY_HIDDEN = false;
        remove_icon();
        register_shortcuts(BINDINGS);
        prepare_capture();
        refresh();
        ready();
    }
    let target = if BUILDER != 0 {
        BUILDER
    } else if EDITOR != 0 {
        EDITOR
    } else if CLICKER != 0 {
        CLICKER
    } else if SETTINGS != 0 {
        SETTINGS
    } else {
        MAIN
    };
    ShowWindow(MAIN, 9);
    SetForegroundWindow(target);
}
unsafe fn tray_menu(x: i32, y: i32) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        restore_window();
        return;
    }
    AppendMenuW(menu, 0, 1, w!("Open"));
    AppendMenuW(menu, 0, 2, w!("Exit"));
    SetMenuDefaultItem(menu, 1, 0);
    SetForegroundWindow(MAIN);
    let action = TrackPopupMenu(menu, 0x102, x, y, 0, MAIN, null());
    DestroyMenu(menu);
    PostMessageW(MAIN, 0, 0, 0);
    match action {
        1 => restore_window(),
        2 => {
            PostMessageW(MAIN, 0x10, 0, 0);
        }
        _ => {
            if TRAY_ADDED {
                Shell_NotifyIconW(3, &mut icon_data());
            }
        }
    }
}
pub(super) unsafe fn tray_message(wparam: W, l: L) {
    if !TRAY_ADDED {
        return;
    }
    match l as u32 & 0xffff {
        0x203 | 0x400 | 0x401 => restore_window(), // double click or keyboard/select
        0x7b if VERSION4 => tray_menu(
            wparam as u16 as i16 as i32,
            (wparam >> 16) as u16 as i16 as i32,
        ),
        0x205 if !VERSION4 => {
            let mut point = Point { x: 0, y: 0 };
            GetCursorPos(&mut point);
            tray_menu(point.x, point.y);
        }
        _ => {}
    }
}
pub(super) unsafe fn taskbar_created(msg: u32) -> bool {
    if TASKBAR_CREATED == 0 || msg != TASKBAR_CREATED {
        return false;
    }
    if TRAY_HIDDEN {
        TRAY_ADDED = false;
        if !add_icon() {
            restore_window();
            status(w!("Tray unavailable - restored window"));
        }
    }
    true
}
pub(super) unsafe fn release_instance() {
    if INSTANCE != 0 {
        CloseHandle(INSTANCE);
        INSTANCE = 0;
    }
}

#[cfg(test)]
static mut MOCK_SHELL_OK: bool = true;
#[cfg(test)]
static mut MOCK_ADDS: usize = 0;
#[cfg(test)]
static mut MOCK_DELETES: usize = 0;
#[cfg(test)]
unsafe fn Shell_NotifyIconW(message: u32, data: *mut NotifyIcon) -> i32 {
    assert_eq!((*data).size, 976);
    if message == 0 {
        MOCK_ADDS += 1;
    }
    if message == 2 {
        MOCK_DELETES += 1;
    }
    MOCK_SHELL_OK as i32
}

#[cfg(test)]
pub(super) unsafe fn tray_regression() {
    assert!(MODE == 0);
    assert!(prepare_capture());
    assert!(register_shortcuts(BINDINGS));
    start_play();
    assert!(MODE == 2);
    assert!(hide_to_tray());
    assert!(TRAY_HIDDEN && TRAY_ADDED && MODE == 0 && !HOTKEYS && KEY_HOOK == 0);
    TASKBAR_CREATED = 0xc123;
    let adds = MOCK_ADDS;
    assert!(taskbar_created(0xc123));
    assert!(TRAY_HIDDEN && TRAY_ADDED && MOCK_ADDS == adds + 1);
    tray_message(1, 0x203);
    assert!(!TRAY_HIDDEN && !TRAY_ADDED && HOTKEYS && KEY_HOOK != 0);
    start_record();
    assert!(MODE == 1);
    assert!(hide_to_tray());
    assert!(MODE == 0 && TRAY_HIDDEN && !HOTKEYS);
    MOCK_SHELL_OK = false;
    assert!(taskbar_created(0xc123));
    assert!(!TRAY_HIDDEN && MODE == 0 && HOTKEYS);
    assert!(!hide_to_tray()); // cannot strand UI if shell is unavailable
    assert!(!TRAY_HIDDEN);
    MOCK_SHELL_OK = true;
    assert!(hide_to_tray());
    let deletes = MOCK_DELETES;
    remove_icon();
    assert!(!TRAY_ADDED && MOCK_DELETES == deletes + 1);
    restore_window();
    TASKBAR_CREATED = 0;
}
