use super::*;
static mut RAW_START_TICK: u32 = 0;
static mut RAW_POINT: Point = Point { x: 0, y: 0 };
static mut RAW_POINT_VALID: bool = false;
static mut RAW_ANCHORED: bool = false;
static mut RAW_LAST_MOVE: u64 = 0;

unsafe fn own_point(p: Point) -> bool {
    GetAncestor(WindowFromPhysicalPoint(p), 2) == MAIN
}
unsafe fn register_raw(enable: bool) -> bool {
    let device = RawDevice {
        usage_page: 1,
        usage: 2,
        flags: if enable { 0x100 } else { 1 }, // INPUTSINK / REMOVE
        target: if enable { MAIN } else { 0 },
    };
    RegisterRawInputDevices(&device, 1, size_of::<RawDevice>() as u32) != 0
}
pub(super) unsafe fn release_hooks() {
    if KEY_HOOK != 0 {
        UnhookWindowsHookEx(KEY_HOOK);
        KEY_HOOK = 0;
    }
    if MOUSE_HOOK != 0 {
        UnhookWindowsHookEx(MOUSE_HOOK);
        MOUSE_HOOK = 0;
    }
    if RAW_REGISTERED && register_raw(false) {
        RAW_REGISTERED = false;
    }
    RAW_POINT_VALID = false;
    RAW_ANCHORED = false;
}
pub(super) unsafe fn record_event(kind: u32, a: i32, b: i32, c: u32) {
    if MODE != 1 {
        return;
    }
    let elapsed = now().saturating_sub(START);
    if COUNT >= MAX || elapsed >= MAX_MS as u64 {
        if !LIMIT_POSTED {
            LIMIT_POSTED = PostMessageW(MAIN, 0x8001, 0, 0) != 0;
        }
        return;
    }
    write(
        EVENTS.add(COUNT),
        Event {
            t: elapsed as u32,
            kind,
            a,
            b,
            c,
        },
    );
    COUNT += 1;
}
pub(super) unsafe extern "system" fn key_hook(code: i32, _w: W, l: L) -> L {
    if code == 0 && MODE == 1 {
        let k = &*(l as *const KeyboardHook);
        if k.flags & 0x10 == 0 && !(0x77..=0x79).contains(&k.vk) && GetForegroundWindow() != MAIN {
            record_event(1, k.vk as i32, k.scan as i32, k.flags & 0x81);
        }
    }
    CallNextHookEx(0, code, _w, l)
}
pub(super) unsafe extern "system" fn mouse_hook(code: i32, w: W, l: L) -> L {
    if code == 0 && MODE == 1 && !MACRO_HYBRID && (0x200..=0x20e).contains(&w) {
        let m = &*(l as *const MouseHook);
        if m.flags & 1 == 0 && !own_point(m.pt) {
            match w {
                0x200 | 0x201 | 0x202 | 0x204 | 0x205 | 0x207 | 0x208 | 0x20a | 0x20b | 0x20c
                | 0x20e => record_event(w as u32, m.pt.x, m.pt.y, m.data),
                _ => {}
            }
        }
    }
    CallNextHookEx(0, code, w, l)
}
// A single native raw mouse stream keeps movement and button transitions in
// packet order. Desktop mode uses the low-level hook for precise screen points.
pub(super) unsafe fn raw_sample(m: &RawMouse, point: Point) {
    if MODE != 1 || !MACRO_HYBRID || !RAW_REGISTERED {
        return;
    }
    if own_point(point) {
        RAW_POINT_VALID = false;
        RAW_ANCHORED = false;
        return;
    }
    let time = now();
    if m.flags & 1 != 0 {
        // Absolute-position devices (e.g. tablets) must not be interpreted
        // as signed relative deltas. MSG.pt is already a screen point.
        record_event(0x200, point.x, point.y, 0);
        RAW_LAST_MOVE = time;
        RAW_ANCHORED = true;
    } else if m.dx != 0 || m.dy != 0 {
        if !RAW_POINT_VALID {
            // Starting via the GUI or crossing out of it: anchor at the
            // first external point instead of replaying travel over our UI.
            record_event(POSITION_ANCHOR, point.x, point.y, 0);
        } else {
            if !RAW_ANCHORED || time.saturating_sub(RAW_LAST_MOVE) >= 120 {
                record_event(POSITION_ANCHOR, RAW_POINT.x, RAW_POINT.y, 0);
            }
            record_event(RELATIVE_MOVE, m.dx, m.dy, 0);
        }
        RAW_LAST_MOVE = time;
        RAW_ANCHORED = true;
    }
    // Preserve button and wheel order from the same raw packet as movement.
    // Click/wheel anchors use the cursor snapshot attached to the message.
    for (flag, kind, data) in [
        (1, 0x201, 0),
        (2, 0x202, 0),
        (4, 0x204, 0),
        (8, 0x205, 0),
        (16, 0x207, 0),
        (32, 0x208, 0),
        (64, 0x20b, 1 << 16),
        (128, 0x20c, 1 << 16),
        (256, 0x20b, 2 << 16),
        (512, 0x20c, 2 << 16),
        (1024, 0x20a, (m.button_data as u32) << 16),
        (2048, 0x20e, (m.button_data as u32) << 16),
    ] {
        if m.buttons & flag != 0 {
            record_event(kind, point.x, point.y, data);
        }
    }
    RAW_POINT = point;
    RAW_POINT_VALID = true;
}
pub(super) unsafe fn raw_message(handle: H, point: Point, message_tick: u32) {
    if MODE != 1
        || !MACRO_HYBRID
        || !RAW_REGISTERED
        || message_tick.wrapping_sub(RAW_START_TICK) > MAX_MS
    {
        return;
    }
    let mut packet: RawInput = core::mem::zeroed();
    let mut len = size_of::<RawInput>() as u32;
    let n = GetRawInputData(
        handle,
        0x10000003,
        (&mut packet as *mut RawInput).cast(),
        &mut len,
        size_of::<RawHeader>() as u32,
    );
    if n == size_of::<RawInput>() as u32
        && packet.header.kind == 0
        && packet.header.size == n
        && packet.header.device != 0
    {
        raw_sample(&packet.mouse, point);
    }
}
pub(super) unsafe fn start_record() {
    if MODE != 0 {
        return;
    }
    if EVENTS.is_null() {
        EVENTS = allocate_events();
        if EVENTS.is_null() {
            status(w!("Insufficient memory"));
            return;
        }
    }
    // Retry any previous raw-input removal failure before starting again.
    release_hooks();
    if RAW_REGISTERED {
        status(w!("Raw input busy; restart app"));
        return;
    }
    KEY_HOOK = SetWindowsHookExW(13, Some(key_hook), INST, 0);
    if HYBRID {
        RAW_REGISTERED = register_raw(true);
    } else {
        MOUSE_HOOK = SetWindowsHookExW(14, Some(mouse_hook), INST, 0);
    }
    if KEY_HOOK == 0 || (HYBRID && !RAW_REGISTERED) || (!HYBRID && MOUSE_HOOK == 0) {
        release_hooks();
        status(w!("Recording input unavailable"));
        return;
    }
    COUNT = 0;
    LIMIT_POSTED = false;
    START = now();
    RAW_START_TICK = GetTickCount();
    MACRO_HYBRID = HYBRID;
    let mut point = Point { x: 0, y: 0 };
    RAW_POINT_VALID = MACRO_HYBRID && GetPhysicalCursorPos(&mut point) != 0 && !own_point(point);
    RAW_POINT = point;
    RAW_ANCHORED = false;
    RAW_LAST_MOVE = START;
    MODE = 1;
    refresh();
    LAST_SECOND = 0;
    recording_status(0);
}
pub(super) unsafe fn end_record() {
    if MODE != 1 {
        return;
    }
    // Correct any accumulated pointer acceleration drift at the end of the
    // captured path. A cursor-locked target already at this pixel is not warped.
    if MACRO_HYBRID
        && RAW_POINT_VALID
        && RAW_ANCHORED
        && COUNT < MAX
        && now().saturating_sub(START) < MAX_MS as u64
    {
        record_event(POSITION_ANCHOR, RAW_POINT.x, RAW_POINT.y, 0);
    }
    MODE = 0;
    release_hooks();
    refresh();
    if RAW_REGISTERED {
        status(w!("Raw input could not unregister"));
    } else {
        ready();
    }
}
