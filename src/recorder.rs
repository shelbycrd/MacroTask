use super::*;
static mut CAPTURE_START_TICK: u32 = 0;
static mut CAPTURE_STOP_TICK: u32 = 0;
static mut STOP_DURATION: u32 = 0;
static mut RAW_POINT: Point = Point { x: 0, y: 0 };
static mut RAW_POINT_VALID: bool = false;
static mut RAW_ANCHORED: bool = false;
static mut RAW_LAST_MOVE: u32 = 0;
static mut RAW_LAST_TICK: u32 = 0;
static mut RAW_FINAL_POINT: Point = Point { x: 0, y: 0 };
static mut RAW_FINAL_VALID: bool = false;
static mut RAW_FINAL_TICK: u32 = 0;
static mut EARLY_START: bool = false;
static mut EARLY_START_TICK: u32 = 0;
static mut START_KEY_HELD: u32 = 0;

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
    RAW_FINAL_VALID = false;
    EARLY_START = false;
    START_KEY_HELD = 0;
}

// Arm the input sources before the first activation. Idle messages are
// discarded without decoding raw packets or retaining keystrokes.
pub(super) unsafe fn prepare_capture() -> bool {
    if EVENTS.is_null() {
        EVENTS = allocate_events();
        if EVENTS.is_null() {
            return false;
        }
    }
    if KEY_HOOK == 0 {
        KEY_HOOK = SetWindowsHookExW(13, Some(key_hook), INST, 0);
    }
    if HYBRID && !RAW_REGISTERED {
        RAW_REGISTERED = register_raw(true);
    } else if !HYBRID && MOUSE_HOOK == 0 {
        MOUSE_HOOK = SetWindowsHookExW(14, Some(mouse_hook), INST, 0);
    }
    capture_ready()
}

unsafe fn capture_ready() -> bool {
    !EVENTS.is_null()
        && KEY_HOOK != 0
        && if HYBRID {
            RAW_REGISTERED
        } else {
            MOUSE_HOOK != 0
        }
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
            // Keep the original time until the stop tail has been drained.
            t: elapsed,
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
    if code == 0 {
        let k = &*(l as *const KeyboardHook);
        let up = k.flags & 0x80 != 0;
        if k.flags & 0x10 != 0 {
            return CallNextHookEx(0, code, _w, l);
        }
        if START_KEY_HELD != 0 && k.vk == START_KEY_HELD {
            if up {
                START_KEY_HELD = 0;
            }
            return CallNextHookEx(0, code, _w, l);
        }
        // The native hook precedes the posted WM_HOTKEY. Begin capture here
        // so a subsequent sent keyboard callback cannot overtake the hotkey.
        if MODE == 0
            && !DIALOG
            && !TRAY_HIDDEN
            && !up
            && record_binding_matches(k.vk)
            && capture_ready()
        {
            if begin_capture(k.time) {
                START_KEY_HELD = k.vk;
                EARLY_START = true;
                EARLY_START_TICK = k.time;
                suppress_start_modifiers(BINDINGS[0] >> 8);
                PostMessageW(MAIN, 0x8002, 0, 0);
            }
        } else if MODE == 1 && GetForegroundWindow() != MAIN {
            if let Some(t) = capture_time(k.time) {
                if allow_capture_key(k.vk, up) {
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
    // The toolbar often receives the stop click after the last external
    // motion. Keep that external pixel separate from the UI-relative anchor.
    if m.flags & 1 != 0 || m.dx != 0 || m.dy != 0 || (RAW_FINAL_VALID && m.buttons != 0) {
        RAW_FINAL_POINT = point;
        RAW_FINAL_VALID = true;
        RAW_FINAL_TICK = tick;
    }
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
    start_record_at(GetTickCount());
}

pub(super) unsafe fn start_record_at(tick: u32) {
    start_record_from(tick, false);
}

pub(super) unsafe fn start_record_from(tick: u32, from_ui: bool) {
    if MODE != 0 || DIALOG {
        return;
    }
    if !prepare_capture() {
        status(w!("Recording input unavailable"));
        return;
    }
    if begin_capture(tick) {
        if from_ui {
            // A keyboard-operated native Record button may activate on Enter
            // down. Ignore that release even after focus returns to target.
            for key in [0x0d, 0x20] {
                if GetAsyncKeyState(key) < 0 {
                    START_KEY_HELD = key as u32;
                    break;
                }
            }
        }
        // Clicking the toolbar transiently takes focus. Return to the prior
        // target just as playback does, so typing can begin immediately.
        if from_ui && GetForegroundWindow() == MAIN && PREV != 0 && IsWindow(PREV) != 0 {
            SetForegroundWindow(PREV);
        }
        show_record_started();
    }
}

unsafe fn begin_capture(start_tick: u32) -> bool {
    if MODE != 0 || !capture_ready() {
        return false;
    }
    let age = GetTickCount().wrapping_sub(start_tick);
    let started = now().saturating_sub(if age <= MAX_MS { age as u64 } else { 0 });
    let mut point = Point { x: 0, y: 0 };
    let point_valid = HYBRID && GetPhysicalCursorPos(&mut point) != 0;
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
    RAW_FINAL_VALID = false;
    reset_capture_keys();
    MODE = 1;
    LAST_SECOND = 0;
    true
}

pub(super) unsafe fn consume_early_start(tick: u32) -> bool {
    if !EARLY_START {
        return false;
    }
    let age = tick.wrapping_sub(EARLY_START_TICK);
    // Match the original event, not an arbitrary later Record press. The
    // message may arrive after Stop but must never restart the recorder.
    if age <= 32 {
        EARLY_START = false;
        true
    } else {
        if age < 0x8000_0000 {
            EARLY_START = false;
        }
        false
    }
}

pub(super) unsafe fn show_record_started() {
    if MODE != 1 {
        return;
    }
    refresh();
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

// Stable merge by source tick, not callback arrival. Equal-tick packets have
// no finer shared Windows timestamp; retain their original delivery order.
// Allocate scratch only for a recording that actually contains inversions.
unsafe fn order_capture() -> bool {
    let ticks = capture_ticks();
    let offset = |tick: u32| tick.wrapping_sub(CAPTURE_START_TICK);
    if !(1..COUNT).any(|i| offset(read(ticks.add(i - 1))) > offset(read(ticks.add(i)))) {
        return true;
    }
    let scratch = VirtualAlloc(
        null_mut(),
        COUNT * (size_of::<Event>() + size_of::<u32>()),
        0x3000,
        4,
    )
    .cast::<Event>();
    if scratch.is_null() {
        return false;
    }
    let scratch_ticks = scratch.add(COUNT).cast::<u32>();
    let (mut src, mut st, mut dst, mut dt) = (EVENTS, ticks, scratch, scratch_ticks);
    let mut width = 1;
    while width < COUNT {
        let mut base = 0;
        while base < COUNT {
            let mid = (base + width).min(COUNT);
            let end = (mid + width).min(COUNT);
            let (mut a, mut b) = (base, mid);
            for out in base..end {
                let i = if a < mid
                    && (b == end || offset(read(st.add(a))) <= offset(read(st.add(b))))
                {
                    let i = a;
                    a += 1;
                    i
                } else {
                    let i = b;
                    b += 1;
                    i
                };
                write(dst.add(out), read(src.add(i)));
                write(dt.add(out), read(st.add(i)));
            }
            base = end;
        }
        core::mem::swap(&mut src, &mut dst);
        core::mem::swap(&mut st, &mut dt);
        width *= 2;
    }
    if src != EVENTS {
        core::ptr::copy_nonoverlapping(src, EVENTS, COUNT);
        core::ptr::copy_nonoverlapping(st, ticks, COUNT);
    }
    VirtualFree(scratch.cast(), 0, 0x8000);
    true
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
    if RAW_FINAL_VALID && !within_stop(RAW_FINAL_TICK) {
        RAW_FINAL_VALID = false;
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
    let ordered = order_capture();
    DURATION = STOP_DURATION;
    let mut last = 0;
    for i in 0..COUNT {
        let mut e = event(i);
        e.t = e.t.min(DURATION).max(last);
        last = e.t;
        write(EVENTS.add(i), e);
    }
    // Correct any accumulated pointer acceleration drift at the end of the
    // captured path. A cursor-locked target already at this pixel is not warped.
    if MACRO_HYBRID && RAW_FINAL_VALID && COUNT < MAX && DURATION < MAX_MS {
        record_at(
            POSITION_ANCHOR,
            RAW_FINAL_POINT.x,
            RAW_FINAL_POINT.y,
            0,
            CAPTURE_STOP_TICK,
            DURATION,
        );
    }
    MODE = 0;
    STOPPING = false;
    // Keep the sources armed for the next activation; idle callbacks discard
    // input and never append or persist it. Shutdown removes both sources.
    RAW_POINT_VALID = false;
    RAW_ANCHORED = false;
    RAW_FINAL_VALID = false;
    refresh();
    if !ordered {
        status(w!("Input order could not be corrected"));
    } else if budget == 0 {
        status(w!("Input tail limit reached"));
    } else if LIMIT_POSTED || COUNT >= MAX || DURATION >= MAX_MS {
        status(w!("Recording limit reached"));
    } else {
        ready();
    }
}
