use super::*;

pub(super) unsafe fn status(s: *const u16) {
    SetWindowTextW(STATUS, s);
}

pub(super) unsafe fn refresh() {
    let idle = MODE == 0;
    EnableWindow(REC, (MODE != 2) as i32);
    EnableWindow(
        PLAY,
        (MODE == 2 || (idle && COUNT > 0 && STOP_HOTKEY)) as i32,
    );
    for h in [SPEED_BTN, LOOP_BTN, SETTINGS_BTN] {
        EnableWindow(h, idle as i32);
    }
    SetWindowTextW(REC, if MODE == 1 { w!("Stop") } else { w!("Record") });
    SetWindowTextW(PLAY, if MODE == 2 { w!("Stop") } else { w!("Play") });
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
    let h = CreateWindowExW(
        0,
        class,
        title,
        0x50000000 | style,
        x,
        y,
        width,
        height,
        parent,
        id as H,
        INST,
        null_mut(),
    );
    SendMessageW(h, 0x30, LABEL as W, 1);
    h
}

static INFINITY: [u16; 2] = [0x221e, 0];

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
        _ => {}
    }
}

pub(super) unsafe extern "system" fn wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
        0x2b if l != 0 => {
            draw(&*(l as *const DrawItem));
            1
        }
        0x0006 => {
            // A settings or file dialog is not the application to replay into.
            if wparam & 0xffff != 0 && !DIALOG && l != 0 && l != h && GetAncestor(l, 3) != h {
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
            if valid_hotkey_message(wparam, l) {
                command(wparam as u32);
            }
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
            unregister_shortcuts();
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
    let button =
        |title, id, x, width| control_on(MAIN, w!("BUTTON"), title, id, x, 4, width, 30, 0x1000b);
    REC = button(w!("Record"), 101, 5, 74);
    PLAY = button(w!("Play"), 102, 82, 65);
    SPEED_BTN = button(w!("1x"), 106, 150, 47);
    LOOP_BTN = button(INFINITY.as_ptr(), 107, 200, 46);
    SETTINGS_BTN = button(w!("Settings"), 108, 249, 30);
    STATUS = control_on(MAIN, w!("STATIC"), w!("Ready"), 109, 8, 36, 268, 17, 0x200);
    if REC == 0 || PLAY == 0 || SPEED_BTN == 0 || LOOP_BTN == 0 || SETTINGS_BTN == 0 || STATUS == 0
    {
        ExitProcess(4);
    }
}

static mut LABEL: H = 0;
static mut ICONS: H = 0;

// One compact row, native keyboard focus and accessibility names. Settings
// has an icon-only face but keeps its full accessible button name.
unsafe fn draw(d: &DrawItem) {
    if !matches!(d.id, 101 | 102 | 106 | 107 | 108) {
        return;
    }
    let dc = d.dc;
    let disabled = d.state & 4 != 0;
    let pressed = d.state & 1 != 0;
    let stopping = (d.id == 101 && MODE == 1) || (d.id == 102 && MODE == 2);
    let (mut bg, mut ink) = if stopping {
        (0x3c38c2, 0xffffff)
    } else {
        match d.id {
            101 => (0xece8fc, 0x3026a6),
            102 => (0xe5f2e3, 0x315820),
            _ => (0xf8f7f6, 0x403832),
        }
    };
    if disabled {
        bg = 0xeaeaea;
        ink = 0x938e89;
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
    let icon: u16 = if stopping {
        0xe71a
    } else {
        match d.id {
            101 => 0xe7c8,
            102 => 0xe768,
            106 => 0xec4a,
            107 => 0xe8ee,
            _ => 0xe713,
        }
    };
    let mut r = Rect {
        left: 2,
        top: 0,
        right: if d.id == 108 { d.rect.right - 2 } else { 19 },
        bottom: d.rect.bottom,
    };
    DrawTextW(dc, &icon, 1, &mut r, 0x25);
    if d.id != 108 {
        SelectObject(dc, LABEL);
        let mut label = [0u16; 24];
        let n = GetWindowTextW(d.window, label.as_mut_ptr(), 24);
        r.left = 18;
        r.right = d.rect.right - 2;
        DrawTextW(dc, label.as_ptr(), n, &mut r, 0x25);
    }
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
    if REPEAT == 0 {
        status(w!("Playing  |  Unlimited"));
    } else {
        Line::new()
            .text(b"Playing  |  ")
            .number((REPEAT - REMAINING + 1) as usize)
            .text(b"/")
            .number(REPEAT as usize)
            .show();
    }
}
