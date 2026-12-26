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
    SetWindowTextW(
        REC,
        if MODE == 1 {
            w!("End F8")
        } else {
            w!("Rec F8")
        },
    );
}
pub(super) unsafe fn ready() {
    let mut out = [0u16; 48];
    let prefix = b"Ready | ";
    let mut n = 0;
    for b in prefix {
        out[n] = *b as u16;
        n += 1;
    }
    let mut digits = [0u16; 10];
    let mut d = 0;
    let mut v = COUNT;
    loop {
        digits[d] = (v % 10) as u16 + 48;
        d += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while d > 0 {
        d -= 1;
        out[n] = digits[d];
        n += 1;
    }
    for b in b" events" {
        out[n] = *b as u16;
        n += 1;
    }
    status(out.as_ptr());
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
    SendMessageW(h, 0x30, GetStockObject(17) as W, 1);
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
                        2 => w!("2 runs"),
                        5 => w!("5 runs"),
                        10 => w!("10 runs"),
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
                    SetWindowTextW(
                        PIN_BTN,
                        if PINNED {
                            w!("Pin: on")
                        } else {
                            w!("Pin: off")
                        },
                    );
                } else {
                    status(w!("Could not change pin"));
                }
            }
        }
        _ => {}
    }
}
pub(super) unsafe extern "system" fn wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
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
                status(w!("Recording limit reached"));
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
            release_hooks();
            for i in 101..=103 {
                UnregisterHotKey(h, i);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wparam, l),
    }
}

pub(super) unsafe fn init_controls() {
    REC = control(w!("BUTTON"), w!("Record"), 101, 8, 8, 71, 27, 0x10000);
    PLAY = control(w!("BUTTON"), w!("Play F9"), 102, 84, 8, 71, 27, 0x10000);
    STOP = control(w!("BUTTON"), w!("Stop F10"), 103, 160, 8, 71, 27, 0x10000);
    SPEED_BTN = control(w!("BUTTON"), w!("1x"), 106, 236, 8, 64, 27, 0x10000);
    OPEN = control(w!("BUTTON"), w!("Open"), 104, 8, 40, 71, 25, 0x10000);
    SAVE = control(w!("BUTTON"), w!("Save"), 105, 84, 40, 71, 25, 0x10000);
    LOOP_BTN = control(w!("BUTTON"), w!("Once"), 107, 160, 40, 71, 25, 0x10000);
    PIN_BTN = control(w!("BUTTON"), w!("Pin: on"), 108, 236, 40, 64, 25, 0x10000);
    STATUS = control(w!("STATIC"), w!("Ready"), 109, 9, 70, 292, 20, 0);
    if REC == 0
        || PLAY == 0
        || STOP == 0
        || OPEN == 0
        || SAVE == 0
        || SPEED_BTN == 0
        || LOOP_BTN == 0
        || PIN_BTN == 0
        || STATUS == 0
    {
        ExitProcess(4);
    }
}
