use super::*;
pub(super) static mut PAUSED: bool = false;
pub(super) static mut PAUSE_REQUEST: bool = false;
static mut PAUSED_AT: u64 = 0;
static mut NEXT_PROGRESS: u64 = 0;
static mut SHOWN: usize = 0;

// Suspend only between gestures. Never strand a held input or synthesize
// a second press when resuming. Emergency Stop remains active in mode 2.
unsafe fn pause_if_safe() -> bool {
    if !PAUSE_REQUEST || BUTTONS != 0 || (0..256).any(|i| KEYS[i] != 0) {
        return false;
    }
    PAUSED_AT = now();
    PAUSE_REQUEST = false;
    PAUSED = true;
    if TIMER {
        timeEndPeriod(1);
        TIMER = false;
    }
    refresh();
    playing_status();
    true
}
pub(super) unsafe fn toggle_pause() {
    if MODE != 2 {
        return;
    }
    if PAUSED {
        if !STOP_HOTKEY {
            finish_play(w!("Stop shortcut unavailable"));
            return;
        }
        if GetForegroundWindow() == MAIN {
            if PREV == 0 || IsWindow(PREV) == 0 || SetForegroundWindow(PREV) == 0 {
                status(w!("Cannot restore target"));
                return;
            }
        }
        START += now().saturating_sub(PAUSED_AT);
        TIMER = timeBeginPeriod(1) == 0;
        PAUSED = false;
    } else {
        PAUSE_REQUEST = !PAUSE_REQUEST;
        if pause_if_safe() {
            return;
        }
        // A toolbar click can take focus mid-chord. Return it before
        // continuing, or abort through the normal input-release path.
        if GetForegroundWindow() == MAIN
            && (PREV == 0 || IsWindow(PREV) == 0 || SetForegroundWindow(PREV) == 0)
        {
            finish_play(w!("Cannot restore target"));
            return;
        }
    }
    refresh();
    playing_status();
}

pub(super) unsafe fn send_key(vk: u16, scan: u16, flags: u32) -> bool {
    let scan_mode = scan != 0;
    let input = Input {
        kind: 1,
        data: InputData {
            key: KeyInput {
                vk: if scan_mode { 0 } else { vk },
                scan,
                flags: flags | if scan_mode { 8 } else { 0 },
                time: 0,
                extra: 0,
            },
        },
    };
    SendInput(1, &input, size_of::<Input>() as i32) == 1
}
pub(super) unsafe fn send_mouse(flags: u32, data: u32) -> bool {
    send_mouse_motion(flags, data, 0, 0)
}
unsafe fn send_mouse_motion(flags: u32, data: u32, dx: i32, dy: i32) -> bool {
    let input = Input {
        kind: 0,
        data: InputData {
            mouse: MouseInput {
                dx,
                dy,
                data,
                flags,
                time: 0,
                extra: 0,
            },
        },
    };
    SendInput(1, &input, size_of::<Input>() as i32) == 1
}
pub(super) unsafe fn position_exact(x: i32, y: i32) -> bool {
    let mut actual = Point { x: 0, y: 0 };
    if GetPhysicalCursorPos(&mut actual) != 0 && actual.x == x && actual.y == y {
        return true; // Do not warp a locked cursor already at its anchor.
    }
    SetPhysicalCursorPos(x, y) != 0
        && GetPhysicalCursorPos(&mut actual) != 0
        && actual.x == x
        && actual.y == y
}
pub(super) unsafe fn release_inputs() -> bool {
    let mut ok = true;
    let keys = addr_of_mut!(KEYS).cast::<u32>();
    for i in 0..256 {
        let k = read(keys.add(i));
        if k != 0 {
            let vk = i as u16;
            let scan = (k & 0xffff) as u16;
            let flags = 2 | ((k >> 16) & 1);
            if !send_key(vk, scan, flags) && !send_key(vk, scan, flags) {
                ok = false;
            }
            write(keys.add(i), 0);
        }
    }
    if BUTTONS & 1 != 0 && !send_mouse(4, 0) && !send_mouse(4, 0) {
        ok = false;
    }
    if BUTTONS & 2 != 0 && !send_mouse(16, 0) && !send_mouse(16, 0) {
        ok = false;
    }
    if BUTTONS & 4 != 0 && !send_mouse(64, 0) && !send_mouse(64, 0) {
        ok = false;
    }
    if BUTTONS & 8 != 0 && !send_mouse(256, 1) && !send_mouse(256, 1) {
        ok = false;
    }
    if BUTTONS & 16 != 0 && !send_mouse(256, 2) && !send_mouse(256, 2) {
        ok = false;
    }
    BUTTONS = 0;
    ok
}
pub(super) unsafe fn finish_play(message: *const u16) {
    if MODE != 2 {
        return;
    }
    PAUSED = false;
    PAUSE_REQUEST = false;
    MODE = 0;
    let released = release_inputs();
    if TIMER {
        timeEndPeriod(1);
        TIMER = false;
    }
    refresh();
    if !released {
        status(w!("Release blocked; check inputs"));
    } else if message.is_null() {
        ready();
    } else {
        status(message);
    }
}
pub(super) unsafe fn start_play() {
    if MODE != 0 || COUNT == 0 {
        return;
    }
    if !STOP_HOTKEY {
        status(w!("Stop shortcut busy - open Settings"));
        return;
    }
    if macro_uses_shortcut() {
        status(w!("Macro uses a shortcut - change binding"));
        return;
    }
    if GetForegroundWindow() == MAIN && PREV != 0 && IsWindow(PREV) != 0 {
        SetForegroundWindow(PREV);
    }
    // Never start injecting keys into MacroTask itself.
    INDEX = 0;
    REMAINING = REPEAT;
    MODE = 2;
    START = now() + 350;
    SHOWN = 0;
    NEXT_PROGRESS = START;
    TIMER = timeBeginPeriod(1) == 0;
    refresh();
    playing_status();
}
pub(super) unsafe fn dispatch_event(e: Event) -> bool {
    if e.kind == 1 {
        if GetForegroundWindow() == MAIN {
            return false;
        }
        let up = e.c & 0x80 != 0;
        let ext = e.c & 1;
        if !up && would_trigger_shortcut(e.a as u32) {
            return false;
        }
        if !send_key(e.a as u16, e.b as u16, ext | if up { 2 } else { 0 }) {
            return false;
        }
        if (1..256).contains(&e.a) {
            write(
                addr_of_mut!(KEYS).cast::<u32>().add(e.a as usize),
                if up {
                    0
                } else {
                    0x80000000 | (ext << 16) | (e.b as u32 & 0xffff)
                },
            );
        }
        return true;
    }
    if e.kind == RELATIVE_MOVE {
        // Signed device movement, not a cursor teleport. Prevent the system
        // from coalescing adjacent WM_MOUSEMOVE messages during replay.
        return send_mouse_motion(0x2001, 0, e.a, e.b);
    }
    if e.kind == POSITION_ANCHOR {
        return position_exact(e.a, e.b);
    }
    // MSLLHOOKSTRUCT.pt already supplies physical desktop pixels, including negative origins.
    if e.kind == 0x200 {
        return SetPhysicalCursorPos(e.a, e.b) != 0;
    }
    // Stop rather than interacting with our own controls.
    if GetAncestor(WindowFromPhysicalPoint(Point { x: e.a, y: e.b }), 2) == MAIN {
        return false;
    }
    // Cursor clipping or a missing monitor can redirect a successful move.
    if !position_exact(e.a, e.b) {
        return false;
    }
    let (flag, data, down, up) = match e.kind {
        0x201 => (2, 0, 1, 0),
        0x202 => (4, 0, 0, 1),
        0x204 => (8, 0, 2, 0),
        0x205 => (16, 0, 0, 2),
        0x207 => (32, 0, 4, 0),
        0x208 => (64, 0, 0, 4),
        0x20a => (0x800, (e.c >> 16) as i16 as i32 as u32, 0, 0),
        0x20e => (0x1000, (e.c >> 16) as i16 as i32 as u32, 0, 0),
        0x20b => (128, e.c >> 16, if e.c >> 16 == 1 { 8 } else { 16 }, 0),
        0x20c => (256, e.c >> 16, 0, if e.c >> 16 == 1 { 8 } else { 16 }),
        _ => return false,
    };
    if !send_mouse(flag, data) {
        return false;
    }
    BUTTONS = (BUTTONS | down) & !up;
    true
}
// Round up rather than delivering an event before its scaled deadline.
pub(super) fn scaled_time(ms: u32, speed: u32) -> u64 {
    (ms as u64 * 100 + speed as u64 - 1) / speed as u64
}

// MsgWaitForMultipleObjectsEx also wakes on UI and hotkeys. A full
// scaled day at the slowest speed fits u32, so long gaps need no polling.
unsafe fn wait_until(due: u64, n: u64) -> u32 {
    if INDEX != SHOWN && (n >= NEXT_PROGRESS || due - n >= 200 || INDEX == COUNT) {
        SHOWN = INDEX;
        playing_status();
        NEXT_PROGRESS = n + 200;
        return due.saturating_sub(now()) as u32;
    }
    (due - n) as u32
}
pub(super) unsafe fn playback_tick() -> u32 {
    if MODE == 1 {
        if STOPPING {
            complete_recording();
            return u32::MAX;
        }
        let elapsed = now().saturating_sub(START);
        if elapsed >= MAX_MS as u64 || COUNT >= MAX {
            end_record();
            complete_recording();
            status(w!("Recording limit reached"));
            return u32::MAX;
        }
        let seconds = elapsed as usize / 1000;
        if seconds != LAST_SECOND {
            LAST_SECOND = seconds;
            recording_status(seconds);
        }
        return 1000 - (elapsed % 1000) as u32;
    }
    if MODE != 2 || PAUSED {
        return u32::MAX;
    }
    let n = now();
    if n < START {
        return (START - n).min(1000) as u32;
    }
    // Bound work per cycle so UI and emergency hotkeys remain responsive.
    let mut budget = 16;
    while INDEX < COUNT && budget > 0 {
        let e = event(INDEX);
        let due = START + scaled_time(e.t, SPEED);
        let n = now();
        if n < due {
            return wait_until(due, n);
        }
        if !dispatch_event(e) {
            finish_play(w!("Target missed / input blocked"));
            return u32::MAX;
        }
        INDEX += 1;
        if pause_if_safe() {
            return u32::MAX;
        }
        budget -= 1;
    }
    if INDEX == COUNT {
        // Preserve the gap between the final recorded action and Stop, even
        // for keyboard-only macros and Desktop mode. Keep held input active
        // until the actual recording endpoint or an emergency stop.
        if HAS_DURATION {
            let due = START + scaled_time(DURATION, SPEED);
            let n = now();
            if n < due {
                return wait_until(due, n);
            }
        }
        if REPEAT != 0 && REMAINING <= 1 {
            finish_play(null());
            return u32::MAX;
        }
        if !release_inputs() {
            finish_play(w!("Release blocked; check inputs"));
            return u32::MAX;
        }
        {
            if REPEAT != 0 {
                REMAINING -= 1;
            }
            INDEX = 0;
            playing_status();
            START = now() + 250;
            SHOWN = 0;
            NEXT_PROGRESS = START;
            if pause_if_safe() {
                return u32::MAX;
            }
            return 250;
        }
    }
    if now() >= NEXT_PROGRESS {
        SHOWN = INDEX;
        playing_status();
        NEXT_PROGRESS = now() + 200;
    }
    0
}
