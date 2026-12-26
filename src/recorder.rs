use super::*;
static mut CAPTURE_START_TICK: u32 = 0;
static mut CAPTURE_STOP_TICK: u32 = 0;
static mut STOP_DURATION: u32 = 0;
static mut RAW_POINT: Point = Point { x: 0, y: 0 };
static mut RAW_POINT_VALID: bool = false;
static mut RAW_ANCHORED: bool = false;
static mut RAW_LAST_MOVE: u32 = 0;
static mut RAW_LAST_TICK: u32 = 0;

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
// QPC provides the fine-grained timeline; the originating Windows message
// timestamp provides a queue-age estimate and an explicit capture boundary.
unsafe fn elapsed_at(tick: u32) -> u32 {
    let elapsed = now().saturating_sub(START);
    let age = GetTickCount().wrapping_sub(tick);
    let age = if age <= MAX_MS { age as u64 } else { 0 };
    elapsed.saturating_sub(age).min(MAX_MS as u64) as u32
}
unsafe fn within_stop(tick: u32) -> bool {
    let offset = tick.wrapping_sub(CAPTURE_START_TICK);
    offset <= MAX_MS && (!STOPPING || offset <= CAPTURE_STOP_TICK.wrapping_sub(CAPTURE_START_TICK))
}
unsafe fn capture_time(tick: u32) -> Option<u32> {
    if MODE != 1 || !within_stop(tick) {
        None
    } else {
        Some(elapsed_at(tick))
    }
}
unsafe fn record_at(kind: u32, a: i32, b: i32, c: u32, tick: u32, elapsed: u32) {
    if MODE != 1 || !within_stop(tick) {
        return;
    }
    if COUNT >= MAX || elapsed >= MAX_MS {
        if !LIMIT_POSTED {
            LIMIT_POSTED = PostMessageW(MAIN, 0x8001, 0, 0) != 0;
        }
        return;
    }
    write(
        EVENTS.add(COUNT),
        Event {
            // Hooks and queued raw input can be delivered out of order. Do
            // not manufacture a negative delay in the serialized timeline.
            t: if COUNT == 0 {
                elapsed
            } else {
                elapsed.max(event(COUNT - 1).t)
            },
            kind,
            a,
            b,
            c,
        },
    );
    write(capture_ticks().add(COUNT), tick);
    COUNT += 1;
}
pub(super) unsafe extern "system" fn key_hook(code: i32, _w: W, l: L) -> L {
    if code == 0 && MODE == 1 {
        let k = &*(l as *const KeyboardHook);
        if k.flags & 0x10 == 0 && GetForegroundWindow() != MAIN {
            if let Some(t) = capture_time(k.time) {
                if allow_capture_key(k.vk, k.flags & 0x80 != 0) {
                    record_at(1, k.vk as i32, k.scan as i32, k.flags & 0x81, k.time, t);
                }
            }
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
                | 0x20e => {
                    if let Some(t) = capture_time(m.time) {
                        record_at(w as u32, m.pt.x, m.pt.y, m.data, m.time, t);
                    }
                }
                _ => {}
            }
        }
    }
    CallNextHookEx(0, code, w, l)
}
// A single native raw mouse stream keeps movement and button transitions in
// packet order. Desktop mode uses the low-level hook for precise screen points.
pub(super) unsafe fn raw_sample(m: &RawMouse, point: Point, tick: u32, time: u32) {
    if MODE != 1 || !MACRO_HYBRID || !RAW_REGISTERED {
        return;
    }
    if own_point(point) {
        // Do not record UI input, but retain the physical starting point
        // for the very first packet that leaves our window.
        RAW_POINT = point;
        RAW_POINT_VALID = true;
        RAW_ANCHORED = false;
        RAW_LAST_TICK = tick;
        return;
    }
    RAW_LAST_TICK = tick;
    if m.flags & 1 != 0 {
        // Absolute-position devices (e.g. tablets) must not be interpreted
        // as signed relative deltas. MSG.pt is already a screen point.
        record_at(0x200, point.x, point.y, 0, tick, time);
        RAW_LAST_MOVE = time;
        RAW_ANCHORED = true;
    } else if m.dx != 0 || m.dy != 0 {
        if !RAW_POINT_VALID {
            // Even if the initial position query failed, retain the first
            // device delta. A subsequent anchor corrects the screen pixel.
            record_at(RELATIVE_MOVE, m.dx, m.dy, 0, tick, time);
            record_at(POSITION_ANCHOR, point.x, point.y, 0, tick, time);
        } else {
            if !RAW_ANCHORED || time.saturating_sub(RAW_LAST_MOVE) >= 120 {
                record_at(POSITION_ANCHOR, RAW_POINT.x, RAW_POINT.y, 0, tick, time);
            }
            record_at(RELATIVE_MOVE, m.dx, m.dy, 0, tick, time);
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
            record_at(kind, point.x, point.y, data, tick, time);
        }
    }
    RAW_POINT = point;
    RAW_POINT_VALID = true;
}
pub(super) unsafe fn raw_message(handle: H, point: Point, message_tick: u32) {
    if MODE != 1 || !MACRO_HYBRID || !RAW_REGISTERED {
        return;
    }
    let Some(time) = capture_time(message_tick) else {
        return;
    };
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
        raw_sample(&packet.mouse, point, message_tick, time);
    }
}
pub(super) unsafe fn start_record() {
    if MODE != 0 {
        return;
    }
    // Retry any previous raw-input removal failure before starting again.
    release_hooks();
    if RAW_REGISTERED {
        status(w!("Raw input busy; restart app"));
        return;
    }
    // Establish the timeline and initial cursor snapshot BEFORE enabling
    // capture. WM_INPUT can be queued as soon as registration succeeds.
    let start_tick = GetTickCount();
    let started = now();
    let mut point = Point { x: 0, y: 0 };
    let point_valid = HYBRID && GetPhysicalCursorPos(&mut point) != 0;
    // Raw input is asynchronous: start queuing it immediately, before the
    // first-use allocation or the keyboard hook setup. Nothing is processed
    // or written until registration, allocation and hook setup all succeed.
    if HYBRID {
        RAW_REGISTERED = register_raw(true);
        if !RAW_REGISTERED {
            status(w!("Recording input unavailable"));
            return;
        }
    }
    if EVENTS.is_null() {
        EVENTS = allocate_events();
        if EVENTS.is_null() {
            release_hooks();
            status(w!("Insufficient memory"));
            return;
        }
    }
    KEY_HOOK = SetWindowsHookExW(13, Some(key_hook), INST, 0);
    if !HYBRID {
        MOUSE_HOOK = SetWindowsHookExW(14, Some(mouse_hook), INST, 0);
    }
    if KEY_HOOK == 0 || (HYBRID && !RAW_REGISTERED) || (!HYBRID && MOUSE_HOOK == 0) {
        release_hooks();
        status(w!("Recording input unavailable"));
        return;
    }
    COUNT = 0;
    LIMIT_POSTED = false;
    STOPPING = false;
    HAS_DURATION = true;
    DURATION = 0;
    START = started;
    CAPTURE_START_TICK = start_tick;
    MACRO_HYBRID = HYBRID;
    RAW_POINT_VALID = point_valid;
    RAW_POINT = point;
    RAW_ANCHORED = false;
    RAW_LAST_MOVE = 0;
    RAW_LAST_TICK = start_tick;
    reset_capture_keys();
    MODE = 1;
    refresh();
    LAST_SECOND = 0;
    recording_status(0);
}
pub(super) unsafe fn end_record() {
    end_record_at(GetTickCount());
}
// The hotkey's original queue timestamp is used instead of the time its
// handler runs. Finalization happens outside the window procedure.
pub(super) unsafe fn end_record_at(tick: u32) {
    if MODE != 1 || STOPPING {
        return;
    }
    // A second queued toggle cannot stop a newer session before its start.
    if tick.wrapping_sub(CAPTURE_START_TICK) > 0x7fff_ffff {
        return;
    }
    CAPTURE_STOP_TICK = tick;
    STOP_DURATION = elapsed_at(tick);
    STOPPING = true;
}
pub(super) unsafe fn complete_recording() {
    if MODE != 1 || !STOPPING {
        return;
    }
    // A sent hook callback can run before the posted hotkey is retrieved.
    // Remove any already-recorded input newer than the actual stop message.
    let ticks = capture_ticks();
    let mut kept = 0;
    for i in 0..COUNT {
        let tick = read(ticks.add(i));
        if within_stop(tick) {
            write(EVENTS.add(kept), event(i));
            write(ticks.add(kept), tick);
            kept += 1;
        }
    }
    COUNT = kept;
    if !within_stop(RAW_LAST_TICK) {
        RAW_POINT_VALID = false;
        RAW_ANCHORED = false;
    }
    // WM_HOTKEY jumps ahead of WM_INPUT in the thread queue. Drain the
    // already-posted mouse packets up through the stop boundary, not beyond.
    // The bounded tail prevents a pathological queue from trapping the UI.
    let mut budget = 8192;
    if RAW_REGISTERED {
        let mut msg: Msg = core::mem::zeroed();
        while budget != 0
            && COUNT < MAX
            && MODE == 1
            && PeekMessageW(&mut msg, MAIN, 0xff, 0xff, 1) != 0
        {
            if msg.message == 0x12 {
                PostQuitMessage(msg.w as i32);
                break;
            }
            budget -= 1;
            let accepted = within_stop(msg.time);
            if accepted {
                raw_message(msg.l, msg.pt, msg.time);
            }
            DefWindowProcW(msg.hwnd, msg.message, msg.w, msg.l);
            // Packets are posted in order; a newer packet marks the end of
            // the pre-stop tail. Later packets will be ignored while idle.
            if !accepted && msg.time.wrapping_sub(CAPTURE_STOP_TICK) < 0x8000_0000 {
                break;
            }
        }
    }
    if MODE != 1 {
        return;
    }
    DURATION = STOP_DURATION.max(if COUNT == 0 { 0 } else { event(COUNT - 1).t });
    // Correct any accumulated pointer acceleration drift at the end of the
    // captured path. A cursor-locked target already at this pixel is not warped.
    if MACRO_HYBRID && RAW_POINT_VALID && RAW_ANCHORED && COUNT < MAX && DURATION < MAX_MS {
        record_at(
            POSITION_ANCHOR,
            RAW_POINT.x,
            RAW_POINT.y,
            0,
            CAPTURE_STOP_TICK,
            DURATION,
        );
    }
    MODE = 0;
    STOPPING = false;
    release_hooks();
    refresh();
    if RAW_REGISTERED {
        status(w!("Raw input could not unregister"));
    } else if budget == 0 {
        status(w!("Input tail limit reached"));
    } else if LIMIT_POSTED || COUNT >= MAX || DURATION >= MAX_MS {
        status(w!("Recording limit reached"));
    } else {
        ready();
    }
}
