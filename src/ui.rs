use super::*;
static mut EDIT_BTN: H = 0;
static mut BUILD_BTN: H = 0;

pub(super) unsafe fn status(s: *const u16) {
    SetWindowTextW(STATUS, s);
}

pub(super) unsafe fn refresh() {
    let idle = MODE == 0;
    EnableWindow(EDIT_BTN, (MODE == 2 || (idle && COUNT > 0)) as i32);
    SetWindowTextW(
        EDIT_BTN,
        if MODE != 2 {
            w!("Edit")
        } else if PAUSED {
            w!("Resume")
        } else if PAUSE_REQUEST {
            w!("Cancel")
        } else {
            w!("Pause")
        },
    );
    EnableWindow(REC, (MODE <= 1) as i32);
    EnableWindow(
        PLAY,
        (MODE == 2 || (idle && COUNT > 0 && STOP_HOTKEY)) as i32,
    );
    for h in [SPEED_BTN, LOOP_BTN, SETTINGS_BTN, CLICKER_BTN, BUILD_BTN] {
        EnableWindow(h, idle as i32);
    }
    SetWindowTextW(REC, if MODE == 1 { w!("Stop") } else { w!("Record") });
    SetWindowTextW(PLAY, if MODE == 2 { w!("Stop") } else { w!("Play") });
    InvalidateRect(EDIT_BTN, null(), 0);
    InvalidateRect(REC, null(), 0);
    InvalidateRect(PLAY, null(), 0);
}

pub(super) unsafe fn ready() {
    if !STOP_HOTKEY {
        status(w!("Stop shortcut busy - open Settings"));
    } else if !HOTKEYS {
        status(w!("Shortcut busy - open Settings"));
    } else if COUNT == 0 {
        status(w!("Ready"));
    } else {
        Line::new()
            .text(b"Ready  |  ")
            .number(COUNT)
            .text(if COUNT == 1 { b" event" } else { b" events" })
            .show();
    }
}

pub(super) unsafe fn control_on(
    parent: H,
    class: *const u16,
    title: *const u16,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    style: u32,
) -> H {
    let dpi = window_dpi(parent);
    let h = CreateWindowExW(
        0,
        class,
        title,
        0x50000000 | style,
        scale(x, dpi),
        scale(y, dpi),
        scale(width, dpi),
        scale(height, dpi),
        parent,
        id as H,
        INST,
        null_mut(),
    );
    SendMessageW(h, 0x30, font_for(h, 0) as W, 1);
    h
}

// Both auxiliary panels share the same native window policy and monitor-fit
// calculation. This also avoids duplicating resource/positioning code.
pub(super) unsafe fn owned_panel(
    class: *const u16,
    title: *const u16,
    width: i32,
    height: i32,
) -> H {
    owned_panel_style(class, title, width, height, 0x80c80000)
}
pub(super) unsafe fn owned_panel_style(
    class: *const u16,
    title: *const u16,
    width: i32,
    height: i32,
    style: u32,
) -> H {
    let ex = 0x80 | if PINNED { 8 } else { 0 };
    let mut bounds = Rect {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    if !adjust_bounds(&mut bounds, style, ex, window_dpi(MAIN)) {
        return 0;
    }
    let mut main: Rect = core::mem::zeroed();
    GetWindowRect(MAIN, &mut main);
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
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
    let h = CreateWindowExW(
        ex,
        class,
        title,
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
    if h != 0 {
        style_window(h);
    }
    h
}

static INFINITY: [u16; 2] = [0x221e, 0];

pub(super) unsafe fn command(id: u32) {
    if DIALOG || TRAY_HIDDEN {
        return;
    }
    match id {
        101 => {
            if MODE == 1 {
                end_record();
            } else {
                start_record();
            }
        }
        102 => {
            if MODE == 2 {
                finish_play(null());
            } else {
                start_play();
            }
        }
        103 => {
            if MODE == 1 {
                end_record();
            } else {
                finish_play(null());
            }
        }
        106 if MODE == 0 => {
            SPEED = match SPEED {
                50 => 100,
                100 => 200,
                200 => 400,
                _ => 50,
            };
            SetWindowTextW(
                SPEED_BTN,
                match SPEED {
                    50 => w!("0.5x"),
                    100 => w!("1x"),
                    200 => w!("2x"),
                    _ => w!("4x"),
                },
            );
            InvalidateRect(SPEED_BTN, null(), 0);
        }
        107 if MODE == 0 => {
            REPEAT = match REPEAT {
                0 => 1,
                1 => 2,
                2 => 5,
                5 => 10,
                _ => 0,
            };
            SetWindowTextW(
                LOOP_BTN,
                match REPEAT {
                    1 => w!("1x"),
                    2 => w!("2x"),
                    5 => w!("5x"),
                    10 => w!("10x"),
                    _ => INFINITY.as_ptr(),
                },
            );
            InvalidateRect(LOOP_BTN, null(), 0);
        }
        108 if MODE == 0 => open_settings(),
        111 if MODE == 0 => open_editor(),
        111 if MODE == 2 => toggle_pause(),
        110 if MODE == 0 => open_clicker(),
        112 if MODE == 0 => open_builder(),
        _ => {}
    }
}

pub(super) unsafe fn hotkey_message(id: W, data: L, tick: u32) {
    if TRAY_HIDDEN || EDITOR != 0 {
        return;
    }
    if BUILDER != 0 {
        if registered_hotkey_message(id, data) && hotkey_action(BINDINGS, 2, id) == 103 {
            builder_stop_key();
        }
        return;
    }
    if clicker_emergency(id, data) {
        return;
    }
    if !valid_hotkey_message(id, data) {
        return;
    }
    // The initial physical Record key already opened capture in its hook.
    if id == 101 && consume_early_start(tick) {
        show_record_started();
        return;
    }
    let action = hotkey_action(BINDINGS, MODE as u32, id);
    if MODE == 1 && matches!(action, 101 | 103) {
        end_record_at(tick);
    } else if MODE == 0 && action == 101 {
        start_record_at(tick);
        if MODE == 1 {
            suppress_start_modifiers(BINDINGS[0] >> 8);
        }
    } else {
        command(action);
    }
}

pub(super) unsafe extern "system" fn wnd(h: H, m: u32, wparam: W, l: L) -> L {
    if taskbar_created(m) {
        return 0;
    }
    match m {
        TRAY_MESSAGE => {
            tray_message(wparam, l);
            0
        }
        OPEN_MESSAGE => {
            restore_window();
            0
        }
        0x112 if wparam & 0xfff0 == 0xf020 => {
            hide_to_tray();
            0
        }
        0x11 => 1, // WM_QUERYENDSESSION
        0x16 if wparam != 0 => {
            TRAY_HIDDEN = true;
            stop_automation();
            DestroyWindow(h);
            0
        } // WM_ENDSESSION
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
        0x0006 => {
            // A settings or file dialog is not the application to replay into.
            if wparam & 0xffff != 0 && !DIALOG && l != 0 && l != h && GetAncestor(l, 3) != h {
                PREV = l;
            }
            0
        }
        0x0111 => {
            if wparam >> 16 == 0 {
                let id = (wparam & 0xffff) as u32;
                if TRAY_HIDDEN {
                    return 0;
                }
                if id == 101 && MODE == 0 && !DIALOG {
                    start_record_from(GetMessageTime() as u32, true);
                } else if id == 101 && MODE == 1 {
                    end_record_at(GetMessageTime() as u32);
                } else {
                    command(id);
                }
            }
            0
        }
        0x0312 => {
            hotkey_message(wparam, l, GetMessageTime() as u32);
            0
        }
        0x8002 => {
            show_record_started();
            0
        }
        0x8001 => {
            if MODE == 1 {
                end_record();
            }
            0
        }
        0x0010 => {
            TRAY_HIDDEN = true; // block reentrant activation while closing
            stop_automation();
            DestroyWindow(h);
            0
        }
        0x0002 => {
            remove_icon();
            close_clicker();
            if MODE == 2 {
                finish_play(null());
            }
            if MODE == 1 {
                MODE = 0;
                STOPPING = false;
            }
            release_hooks();
            unregister_shortcuts();
            release_theme();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wparam, l),
    }
}

pub(super) unsafe fn init_controls() {
    let button =
        |title, id, x, width| control_on(MAIN, w!("BUTTON"), title, id, x, 10, width, 40, 0x1000b);
    REC = button(w!("Record"), 101, 10, 81);
    PLAY = button(w!("Play"), 102, 97, 68);
    SPEED_BTN = button(w!("1x"), 106, 171, 52);
    LOOP_BTN = button(INFINITY.as_ptr(), 107, 229, 52);
    SETTINGS_BTN = button(w!("Settings"), 108, 287, 39);
    STATUS = control_on(MAIN, w!("STATIC"), w!("Ready"), 109, 12, 57, 155, 35, 0);
    EDIT_BTN = control_on(
        MAIN,
        w!("BUTTON"),
        w!("Edit"),
        111,
        170,
        56,
        54,
        25,
        0x1000b,
    );
    CLICKER_BTN = control_on(
        MAIN,
        w!("BUTTON"),
        w!("Clicker"),
        110,
        228,
        56,
        55,
        25,
        0x1000b,
    );
    BUILD_BTN = control_on(
        MAIN,
        w!("BUTTON"),
        w!("Build"),
        112,
        287,
        56,
        39,
        25,
        0x1000b,
    );
    SendMessageW(STATUS, 0x30, font_for(STATUS, 1) as W, 1);
    if REC == 0
        || PLAY == 0
        || SPEED_BTN == 0
        || LOOP_BTN == 0
        || SETTINGS_BTN == 0
        || STATUS == 0
        || EDIT_BTN == 0
        || BUILD_BTN == 0
        || CLICKER_BTN == 0
    {
        ExitProcess(4);
    }
}

struct Line {
    buf: [u16; 64],
    len: usize,
}
impl Line {
    fn new() -> Self {
        Self {
            buf: [0; 64],
            len: 0,
        }
    }
    fn text(mut self, s: &[u8]) -> Self {
        for &b in s {
            self.buf[self.len] = b as u16;
            self.len += 1;
        }
        self
    }
    fn number(mut self, v: usize) -> Self {
        if v >= 10 {
            self = self.number(v / 10);
        }
        self.text(&[48 + (v % 10) as u8])
    }
    unsafe fn show(self) {
        status(self.buf.as_ptr());
    }
}

pub(super) unsafe fn recording_status(seconds: usize) {
    Line::new()
        .text(b"Recording  |  ")
        .number(seconds / 60)
        .text(&[
            58,
            48 + (seconds % 60 / 10) as u8,
            48 + (seconds % 10) as u8,
        ])
        .show();
}
pub(super) unsafe fn playing_status() {
    let mut line = Line::new().text(if PAUSED {
        b"Paused "
    } else if PAUSE_REQUEST {
        b"Pausing "
    } else {
        b"Playing "
    });
    if REPEAT != 0 {
        line = line
            .number((REPEAT - REMAINING + 1) as usize)
            .text(b"/")
            .number(REPEAT as usize);
    }
    line.text(b"\r\n")
        .number(INDEX)
        .text(b" / ")
        .number(COUNT)
        .text(b" events")
        .show();
}
