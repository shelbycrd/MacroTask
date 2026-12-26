use super::*;
pub(super) unsafe fn release_hooks() {
    if KEY_HOOK != 0 {
        UnhookWindowsHookEx(KEY_HOOK);
        KEY_HOOK = 0;
    }
    if MOUSE_HOOK != 0 {
        UnhookWindowsHookEx(MOUSE_HOOK);
        MOUSE_HOOK = 0;
    }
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
    if code == 0 && MODE == 1 && (0x200..=0x20e).contains(&w) {
        let m = &*(l as *const MouseHook);
        if m.flags & 1 == 0 && GetAncestor(WindowFromPhysicalPoint(m.pt), 2) != MAIN {
            match w {
                0x200 | 0x201 | 0x202 | 0x204 | 0x205 | 0x207 | 0x208 | 0x20a | 0x20b | 0x20c
                | 0x20e => record_event(w as u32, m.pt.x, m.pt.y, m.data),
                _ => {}
            }
        }
    }
    CallNextHookEx(0, code, w, l)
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
    KEY_HOOK = SetWindowsHookExW(13, Some(key_hook), INST, 0);
    MOUSE_HOOK = SetWindowsHookExW(14, Some(mouse_hook), INST, 0);
    if KEY_HOOK == 0 || MOUSE_HOOK == 0 {
        release_hooks();
        status(w!("Could not record input"));
        return;
    }
    COUNT = 0;
    LIMIT_POSTED = false;
    START = now();
    MODE = 1;
    refresh();
    LAST_SECOND = 0;
    recording_status(0);
}
pub(super) unsafe fn end_record() {
    if MODE != 1 {
        return;
    }
    MODE = 0;
    release_hooks();
    refresh();
    ready();
}
