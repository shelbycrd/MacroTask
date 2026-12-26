use super::*;
pub(super) unsafe fn status(s: *const u16) {
    SetWindowTextW(STATUS, s);
}
pub(super) unsafe fn refresh() {
    let idle = MODE == 0;
    EnableWindow(REC, (MODE != 2) as i32);
    EnableWindow(PLAY, (idle && COUNT > 0 && STOP_HOTKEY) as i32);
    EnableWindow(STOP, (!idle) as i32);
    EnableWindow(OPEN, idle as i32);
    EnableWindow(SAVE, (idle && COUNT > 0) as i32);
    EnableWindow(SPEED_BTN, idle as i32);
    EnableWindow(LOOP_BTN, idle as i32);
    EnableWindow(PIN_BTN, idle as i32);
    EnableWindow(MOUSE_MODE_BTN, idle as i32);
    SetWindowTextW(
        REC,
        if MODE == 1 {
            w!("End F8")
        } else {
            w!("Record F8")
        },
    );
}
pub(super) unsafe fn mode_label() {
    SetWindowTextW(
        MOUSE_MODE_BTN,
        if HYBRID { w!("Hybrid") } else { w!("Desktop") },
    );
    InvalidateRect(MOUSE_MODE_BTN, null(), 0);
}
pub(super) unsafe fn ready() {
    if !STOP_HOTKEY {
        status(w!("F10 busy - play disabled"));
        return;
    }
    if !HOTKEYS {
        status(w!("F8/F9 busy - use buttons"));
        return;
    }
    Line::new()
        .text(if COUNT == 0 {
            b"Ready  |  "
        } else if MACRO_HYBRID {
            b"Hybrid  |  "
        } else {
            b"Desktop  |  "
        })
        .number(COUNT)
        .text(if COUNT == 1 { b" event" } else { b" events" })
        .show();
}
pub(super) unsafe fn control(
    class: *const u16,
    title: *const u16,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    style: u32,
) -> H {
    let h = CreateWindowExW(
        0,
        class,
        title,
        0x50000000 | style,
        x,
        y,
        width,
        height,
        MAIN,
        id as H,
        INST,
        null_mut(),
    );
    SendMessageW(h, 0x30, LABEL as W, 1);
    h
}
pub(super) unsafe fn command(id: u32) {
    if DIALOG {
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
        102 => start_play(),
        103 => {
            if MODE == 1 {
                end_record();
            } else {
                finish_play(null());
            }
        }
        104 => file_dialog(false),
        105 => file_dialog(true),
        106 => {
            if MODE == 0 {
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
            }
        }
        107 => {
            if MODE == 0 {
                REPEAT = match REPEAT {
                    1 => 2,
                    2 => 5,
                    5 => 10,
                    10 => 0,
                    _ => 1,
                };
                SetWindowTextW(
                    LOOP_BTN,
                    match REPEAT {
                        1 => w!("Once"),
                        2 => w!("2x"),
                        5 => w!("5x"),
                        10 => w!("10x"),
                        _ => w!("Loop"),
                    },
                );
            }
        }
        108 => {
            if MODE == 0 {
                let next = !PINNED;
                if SetWindowPos(MAIN, if next { -1 } else { -2 }, 0, 0, 0, 0, 0x13) != 0 {
                    PINNED = next;
                    SetWindowTextW(PIN_BTN, if PINNED { w!("On") } else { w!("Off") });
                } else {
                    status(w!("Could not change pin"));
                }
            }
        }
        110 if MODE == 0 => {
            HYBRID = !HYBRID;
            mode_label();
            status(if HYBRID {
                w!("Next record: raw + anchors")
            } else {
                w!("Next record: screen pixels")
            });
        }
        _ => {}
    }
    if (106..=108).contains(&id) {
        InvalidateRect([SPEED_BTN, LOOP_BTN, PIN_BTN][id as usize - 106], null(), 0);
    }
}
pub(super) unsafe extern "system" fn wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
        0x2b if l != 0 => {
            draw(&*(l as *const DrawItem));
            1
        }

        0x0006 => {
            if wparam & 0xffff != 0 && l != 0 && l != h {
                PREV = l;
            }
            0
        }
        0x0111 => {
            if wparam >> 16 == 0 {
                command((wparam & 0xffff) as u32);
            }
            0
        }
        0x0312 => {
            command(wparam as u32);
            0
        }
        0x8001 => {
            if MODE == 1 {
                end_record();
            }
            0
        }
        0x0010 => {
            DestroyWindow(h);
            0
        }
        0x0002 => {
            if MODE == 2 {
                finish_play(null());
            }
            if MODE == 1 {
                MODE = 0;
                STOPPING = false;
            }
            release_hooks();
            for i in 101..=103 {
                UnregisterHotKey(h, i);
            }
            DeleteObject(LABEL);
            DeleteObject(ICONS);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wparam, l),
    }
}

pub(super) unsafe fn init_controls() {
    LABEL = CreateFontW(-13, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
    ICONS = CreateFontW(
        -14,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        w!("Segoe MDL2 Assets"),
    );
    let button = |title, id, x, y, width, height| {
        control(w!("BUTTON"), title, id, x, y, width, height, 0x1000b)
    };
    REC = button(w!("Record F8"), 101, 5, 4, 96, 29);
    PLAY = button(w!("Play F9"), 102, 104, 4, 85, 29);
    STOP = button(w!("Stop F10"), 103, 192, 4, 87, 29);
    OPEN = button(w!("Open"), 104, 5, 36, 57, 24);
    SAVE = button(w!("Save"), 105, 65, 36, 54, 24);
    SPEED_BTN = button(w!("1x"), 106, 122, 36, 45, 24);
    LOOP_BTN = button(w!("Once"), 107, 170, 36, 62, 24);
    PIN_BTN = button(w!("On"), 108, 235, 36, 44, 24);
    STATUS = control(w!("STATIC"), w!("Ready"), 109, 8, 62, 186, 18, 0x200);
    MOUSE_MODE_BTN = button(w!("Hybrid"), 110, 198, 62, 81, 19);
    if REC == 0
        || PLAY == 0
        || STOP == 0
        || OPEN == 0
        || SAVE == 0
        || SPEED_BTN == 0
        || LOOP_BTN == 0
        || PIN_BTN == 0
        || MOUSE_MODE_BTN == 0
        || STATUS == 0
    {
        ExitProcess(4);
    }
}

static mut LABEL: H = 0;
static mut ICONS: H = 0;
// Owner-drawn native buttons retain keyboard focus, click handling and window text.
unsafe fn draw(d: &DrawItem) {
    if !(101..=108).contains(&d.id) && d.id != 110 {
        return;
    }
    let dc = d.dc;
    let disabled = d.state & 4 != 0;
    let pressed = d.state & 1 != 0;
    let (mut bg, mut ink) = match d.id {
        101 if MODE == 1 => (0x3531bd, 0xffffff),
        101 => (0xe5e5ff, 0x3128ad),
        102 => (0xe2f4dd, 0x365e14),
        108 if PINNED => (0xfbe7d9, 0x864521),
        110 if HYBRID => (0xe1f0ed, 0x365d44),
        _ => (0xffffff, 0x483628),
    };
    if disabled {
        bg = 0xeaeaea;
        ink = 0x807770;
    } else if pressed {
        bg = 0x674734;
        ink = 0xffffff;
    }
    let brush = GetStockObject(18);
    let old_bg = SetDCBrushColor(dc, bg);
    FillRect(dc, &d.rect, brush);
    let old_mode = SetBkMode(dc, 1);
    let old_color = SetTextColor(dc, ink);
    let old_font = SelectObject(dc, ICONS);
    let icon = if d.id == 110 {
        0xe7c9
    } else {
        [
            0xe7c8u16,
            0xe768,
            0xe71a,
            0xe8b7,
            0xe74e,
            0xec4a,
            0xe8ee,
            if PINNED { 0xe77a } else { 0xe718 },
        ][(d.id - 101) as usize]
    };
    let mut r = Rect {
        left: 2,
        top: 0,
        right: 21,
        bottom: d.rect.bottom,
    };
    DrawTextW(dc, &icon, 1, &mut r, 0x25);
    SelectObject(dc, LABEL);
    let mut label = [0u16; 24];
    let n = GetWindowTextW(d.window, label.as_mut_ptr(), 24);
    r.left = 19;
    r.right = d.rect.right - 2;
    DrawTextW(dc, label.as_ptr(), n, &mut r, 0x25);
    if d.state & 0x10 != 0 && d.state & 0x200 == 0 {
        DrawFocusRect(dc, &d.rect);
    }
    SelectObject(dc, old_font);
    SetBkMode(dc, old_mode);
    SetTextColor(dc, old_color);
    SetDCBrushColor(dc, old_bg);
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
        .text(b"Rec  |  ")
        .number(seconds / 60)
        .text(&[
            58,
            48 + (seconds % 60 / 10) as u8,
            48 + (seconds % 10) as u8,
        ])
        .text(b"  |  F8 to end")
        .show();
}
pub(super) unsafe fn playing_status() {
    if REPEAT == 0 {
        status(w!("Play  |  Loop  |  F10 stop"));
    } else {
        Line::new()
            .text(b"Play  |  ")
            .number((REPEAT - REMAINING + 1) as usize)
            .text(b"/")
            .number(REPEAT as usize)
            .text(b"  |  F10 stop")
            .show();
    }
}
