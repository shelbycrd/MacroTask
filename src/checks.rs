//! Isolated tests. Stand-ins prevent desktop capture and playback.
use super::*;
static mut CLOCK: u64 = 0;
static mut SENT: usize = 0;
static mut MOVED: usize = 0;
static mut LAST_MOUSE: MouseInput = MouseInput {
    dx: 0,
    dy: 0,
    data: 0,
    flags: 0,
    time: 0,
    extra: 0,
};
static mut REGISTRATIONS: usize = 0;
static mut REMOVALS: usize = 0;
static mut RAW_OK: bool = true;
static mut RAW_PACKET: RawInput = unsafe { core::mem::zeroed() };
static mut REGISTER_DELAY: u64 = 0;
#[derive(Clone, Copy)]
struct QueuedPacket {
    tick: u32,
    point: Point,
    dx: i32,
    dy: i32,
    buttons: u16,
}
static mut QUEUE: [QueuedPacket; 8] = [QueuedPacket {
    tick: 0,
    point: Point { x: 0, y: 0 },
    dx: 0,
    dy: 0,
    buttons: 0,
}; 8];
static mut QUEUE_LEN: usize = 0;
static mut QUEUE_INDEX: usize = 0;
static mut RAW_CLEANED: usize = 0;
static mut CURSOR_OK: bool = true;
static mut OWN_POINT_X: i32 = i32::MIN;
static mut MODIFIERS: u16 = 0;
static mut BLOCK_HOTKEY: i32 = 0;
static mut REGISTERED_KEYS: [u32; 3] = [0; 3];
static mut REGISTERED_MODS: [u32; 3] = [0; 3];
pub(super) unsafe fn RegisterHotKey(_: H, id: i32, mods: u32, vk: u32) -> i32 {
    assert!((101..=103).contains(&id));
    assert!(mods & 0x4000 != 0);
    if id == BLOCK_HOTKEY {
        return 0;
    }
    REGISTERED_KEYS[(id - 101) as usize] = vk;
    REGISTERED_MODS[(id - 101) as usize] = mods & 7;
    1
}
pub(super) unsafe fn UnregisterHotKey(_: H, id: i32) -> i32 {
    REGISTERED_KEYS[(id - 101) as usize] = 0;
    1
}
pub(super) unsafe fn GetAsyncKeyState(vk: i32) -> i16 {
    let bit = match vk {
        0x10 => 1,
        0x11 => 2,
        0x12 => 4,
        _ => 0,
    };
    if MODIFIERS & bit != 0 {
        i16::MIN
    } else {
        0
    }
}
pub(super) unsafe fn now() -> u64 {
    CLOCK
}
pub(super) unsafe fn GetTickCount() -> u32 {
    CLOCK as u32
}
pub(super) unsafe fn GetMessageTime() -> i32 {
    CLOCK as i32
}
// Exercise the exact deferred stop/finalization path used by the message loop.
unsafe fn command(id: u32) {
    super::ui::command(id);
    if STOPPING {
        complete_recording();
    }
}
pub(super) unsafe fn PeekMessageW(msg: *mut Msg, _: H, min: u32, max: u32, flags: u32) -> i32 {
    if min == 0x312 && max == 0x312 && flags == 1 {
        return 0;
    }
    assert!(min == 0xff && max == 0xff && flags == 1);
    if QUEUE_INDEX == QUEUE_LEN {
        return 0;
    }
    let p = QUEUE[QUEUE_INDEX];
    QUEUE_INDEX += 1;
    RAW_PACKET.header.kind = 0;
    RAW_PACKET.header.size = 48;
    RAW_PACKET.header.device = 2;
    RAW_PACKET.mouse.flags = 0;
    RAW_PACKET.mouse.dx = p.dx;
    RAW_PACKET.mouse.dy = p.dy;
    RAW_PACKET.mouse.buttons = p.buttons;
    msg.write(Msg {
        hwnd: MAIN,
        message: 0xff,
        w: 1,
        l: 1,
        time: p.tick,
        pt: p.point,
        private: 0,
    });
    1
}
pub(super) unsafe fn DefWindowProcW(_: H, m: u32, _: W, _: L) -> L {
    if m == 0xff {
        RAW_CLEANED += 1;
    }
    0
}
pub(super) unsafe fn SendInput(n: u32, inp: *const Input, _: i32) -> u32 {
    SENT += n as usize;
    for i in 0..n {
        if (*inp.add(i as usize)).kind == 0 {
            LAST_MOUSE = (*inp.add(i as usize)).data.mouse;
        }
    }
    n
}
pub(super) unsafe fn RegisterRawInputDevices(
    device: *const RawDevice,
    count: u32,
    size: u32,
) -> i32 {
    assert_eq!(count, 1);
    assert_eq!(size, 16);
    assert!((*device).usage_page == 1 && (*device).usage == 2);
    if (*device).flags == 0x100 {
        REGISTRATIONS += 1;
        assert!((*device).target == MAIN);
        CLOCK += REGISTER_DELAY;
        RAW_OK as i32
    } else {
        assert!((*device).flags == 1 && (*device).target == 0);
        REMOVALS += 1;
        1
    }
}
pub(super) unsafe fn GetRawInputData(
    _: H,
    cmd: u32,
    data: *mut u8,
    len: *mut u32,
    header: u32,
) -> u32 {
    assert_eq!(cmd, 0x10000003);
    assert_eq!(header, 24);
    assert!(*len >= 48);
    core::ptr::copy_nonoverlapping(core::ptr::addr_of!(RAW_PACKET).cast::<u8>(), data, 48);
    *len = 48;
    48
}
static mut CURSOR: Point = Point { x: 0, y: 0 };
static mut CLIPPED: bool = false;
pub(super) unsafe fn GetPhysicalCursorPos(out: *mut Point) -> i32 {
    out.write(CURSOR);
    CURSOR_OK as i32
}
pub(super) unsafe fn SetPhysicalCursorPos(x: i32, y: i32) -> i32 {
    CURSOR = Point {
        x: if CLIPPED { 0 } else { x },
        y,
    };
    MOVED += 1;
    1
}
pub(super) fn GetForegroundWindow() -> H {
    1
}
pub(super) fn WindowFromPhysicalPoint(pt: Point) -> H {
    unsafe {
        if pt.x == OWN_POINT_X {
            MAIN
        } else {
            1
        }
    }
}
pub(super) fn GetAncestor(h: H, _: u32) -> H {
    h
}
pub(super) fn SetWindowsHookExW(
    _: i32,
    _: Option<unsafe extern "system" fn(i32, W, L) -> L>,
    _: H,
    _: u32,
) -> H {
    1
}
pub(super) fn UnhookWindowsHookEx(_: H) -> i32 {
    1
}
pub(super) fn CallNextHookEx(_: H, _: i32, _: W, _: L) -> L {
    0
}

#[test]
fn reject_invalid_fields_and_validate_shortcuts() {
    unsafe {
        let key = Event {
            kind: 1,
            t: 8,
            a: 65,
            b: 30,
            c: 0,
        };
        assert!(valid(key, 7, false));
        for a in [0, 255] {
            assert!(!valid(Event { a, ..key }, 0, false));
        }
        // Former default controls are legitimate input when no longer bound.
        for a in [119, 120, 121] {
            assert!(valid(Event { a, ..key }, 0, false));
        }
        assert!(valid_bindings(DEFAULT_BINDINGS));
        for (keys, shared_id) in [([0x77, 0x78, 0x77], 101), ([0x77, 0x78, 0x78], 102)] {
            assert!(valid_bindings(keys));
            assert_eq!(hotkey_action(keys, 0, shared_id), shared_id as u32);
            assert_eq!(hotkey_action(keys, 1, shared_id), 103);
            assert_eq!(hotkey_action(keys, 2, shared_id), 103);
        }
        assert!(!valid_bindings([0x77, 0x77, 0x79]));
        assert!(!valid_bindings([0x7b, 0x78, 0x79]));
        assert!(!valid_bindings([0x52, 0x78, 0x79]));
        assert!(valid_bindings([0x252, 0x478, 0x179]));
        assert!(!valid(key, 9, false));
        assert!(!valid(Event { c: 4, ..key }, 0, false));
        assert!(!valid(
            Event {
                kind: 0x20b,
                c: 0,
                ..key
            },
            0,
            false
        ));
        assert!(!valid(Event { kind: 99, ..key }, 0, false));
        let relative = Event {
            kind: RELATIVE_MOVE,
            a: -35,
            b: 0,
            c: 0,
            t: 10,
        };
        assert!(valid(relative, 10, true));
        assert!(!valid(relative, 10, false));
        assert!(!valid(Event { c: 1, ..relative }, 0, true));
        assert!(!valid(Event { a: 0, ..relative }, 0, true));
        let anchor = Event {
            kind: POSITION_ANCHOR,
            a: 0,
            b: 0,
            ..relative
        };
        assert!(valid(anchor, 0, true));
        assert!(!valid(anchor, 0, false));
    }
}

// Keep this in the single mutable-state regression to avoid concurrent
// access to the simulated clock and playback globals.
unsafe fn pause_regression() {
    let saved = (
        EVENTS,
        COUNT,
        HAS_DURATION,
        DURATION,
        CLOCK,
        STOP_HOTKEY,
        SPEED,
        REPEAT,
        SENT,
    );
    let mut seq = [
        Event {
            t: 20,
            kind: 1,
            a: 65,
            b: 30,
            c: 0,
        },
        Event {
            t: 60,
            kind: 1,
            a: 65,
            b: 30,
            c: 128,
        },
    ];
    EVENTS = seq.as_mut_ptr();
    COUNT = 2;
    HAS_DURATION = true;
    DURATION = 100;
    STOP_HOTKEY = true;
    SPEED = 200;
    REPEAT = 2;
    start_play();
    assert_eq!(playback_tick(), 350);
    toggle_pause();
    CLOCK += 2000;
    assert!(PAUSED && !TIMER && playback_tick() == u32::MAX && INDEX == 0);
    toggle_pause();
    assert_eq!(playback_tick(), 350);
    CLOCK = START + 10;
    assert_eq!(playback_tick(), 20);
    toggle_pause();
    assert!(PAUSE_REQUEST && !PAUSED && KEYS[65] != 0);
    toggle_pause();
    assert!(!PAUSE_REQUEST);
    toggle_pause();
    CLOCK += 20;
    assert_eq!(playback_tick(), u32::MAX);
    assert!(PAUSED && INDEX == 2 && KEYS[65] == 0 && SENT == saved.8 + 2);
    CLOCK += 700;
    toggle_pause();
    assert_eq!(playback_tick(), 20);
    CLOCK += 20;
    assert_eq!(playback_tick(), 250);
    CLOCK += 50;
    toggle_pause();
    CLOCK += 600;
    toggle_pause();
    assert_eq!(playback_tick(), 200);
    toggle_pause();
    finish_play(null());
    assert!(!PAUSED && !PAUSE_REQUEST && !TIMER && MODE == 0);
    write(
        EVENTS,
        Event {
            t: MAX_MS,
            kind: 0x200,
            a: 0,
            b: 0,
            c: 0,
        },
    );
    COUNT = 1;
    DURATION = MAX_MS;
    SPEED = 50;
    start_play();
    CLOCK = START;
    assert_eq!(playback_tick(), MAX_MS * 2);
    toggle_pause();
    CLOCK += 3500;
    toggle_pause();
    assert_eq!(playback_tick(), MAX_MS * 2);
    finish_play(null());
    (
        EVENTS,
        COUNT,
        HAS_DURATION,
        DURATION,
        CLOCK,
        STOP_HOTKEY,
        SPEED,
        REPEAT,
        SENT,
    ) = saved;
}

// All mutable state is exercised in one test, on one thread.
#[test]
fn record_store_replay_and_interrupt() {
    unsafe {
        pause_regression();
        snapshot_regression();
        // Minimized/startup-to-tray state must reject even queued commands.
        TRAY_HIDDEN = true;
        command(101);
        command(102);
        command(107);
        hotkey_message(101, 0x77 << 16, GetTickCount());
        assert!(MODE == 0 && COUNT == 0 && REPEAT == 0);
        TRAY_HIDDEN = false;
        assert!(REPEAT == 0);
        for count in [1, 2, 5, 10, 0] {
            command(107);
            assert!(REPEAT == count);
        }
        HYBRID = false;
        for (x, y) in [(0, 0), (1537, 863), (-1920, -1), (3839, 2159)] {
            let movement = Event {
                kind: 0x200,
                t: 0,
                a: x,
                b: y,
                c: 0,
            };
            for start in [Point { x: 10, y: 17 }, Point { x: -600, y: 990 }] {
                CURSOR = start;
                assert!(dispatch_event(movement));
                assert!(CURSOR.x == x && CURSOR.y == y);
                for kind in [0x201, 0x202, 0x20a] {
                    CURSOR = start;
                    assert!(dispatch_event(Event { kind, ..movement }));
                    assert!(CURSOR.x == x && CURSOR.y == y);
                }
            }
        }
        CLIPPED = true;
        let before = SENT;
        assert!(!dispatch_event(Event {
            kind: 0x201,
            t: 0,
            a: 123,
            b: 300,
            c: 0
        }));
        assert!(SENT == before);
        CLIPPED = false;
        SENT = 0;
        MOVED = 0;
        let mut k = KeyboardHook {
            vk: 65,
            scan: 30,
            flags: 0,
            time: 0,
            extra: 0,
        };
        let mut m = MouseHook {
            pt: Point { x: -7, y: 22 },
            data: 0,
            flags: 0,
            time: 0,
            extra: 0,
        };
        let kp = &k as *const _ as L;
        key_hook(0, 0, kp);
        assert!(COUNT == 0);
        DIALOG = true;
        command(101);
        assert!(MODE == 0);
        DIALOG = false;
        command(101);
        assert!(MODE == 1);
        CLOCK = 100;
        k.time = GetTickCount();
        key_hook(0, 0, &k as *const _ as L);
        CLOCK = 200;
        m.time = GetTickCount();
        mouse_hook(0, 0x201, &m as *const _ as L);
        command(101);
        assert!(
            MODE == 0
                && COUNT == 2
                && event(1).a == -7
                && event(0).t == 100
                && KEY_HOOK != 0
                && MOUSE_HOOK != 0
        );
        let file = std::env::temp_dir().join(format!(
            "MacroTask-{}-{}.loop",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        use std::os::windows::ffi::OsStrExt;
        let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        transfer(path.as_ptr(), true);
        let data = std::fs::read(&file).unwrap();
        assert_eq!(data.len(), 56);
        assert_eq!(&data[0..4], b"LOP3");
        assert!(HAS_DURATION && DURATION == 200);
        COUNT = 0;
        transfer(path.as_ptr(), false);
        assert!(COUNT == 2 && event(1).t == 200);
        transfer(path.as_ptr(), true);
        assert_eq!(data, std::fs::read(&file).unwrap());
        let original = EVENTS;
        for offset in [0, 4, 8, 12, 16, 36, 56, 57] {
            let mut bad = data.clone();
            match offset {
                56 => bad.push(1),
                57 => {
                    bad.pop();
                }
                8 => bad[8..12].fill(0),
                36 => bad[36..40].fill(0),
                _ => bad[offset] = 255,
            }
            std::fs::write(&file, bad).unwrap();
            transfer(path.as_ptr(), false);
            assert!(EVENTS == original && COUNT == 2);
        }
        // Legacy LOP1 still loads and saves byte-for-byte.
        let mut legacy = data[..8].to_vec();
        legacy[3] = b'1';
        legacy.extend_from_slice(&data[16..]);
        std::fs::write(&file, &legacy).unwrap();
        transfer(path.as_ptr(), false);
        assert!(!HAS_DURATION && DURATION == 200 && COUNT == 2);
        transfer(path.as_ptr(), true);
        assert_eq!(legacy, std::fs::read(&file).unwrap());
        std::fs::remove_file(file).unwrap();
        command(102);
        assert!(MODE == 0 && SENT == 0);
        STOP_HOTKEY = true;
        for speed in [50, 100, 200, 400] {
            for runs in [1, 2, 5, 10] {
                SPEED = speed;
                REPEAT = runs;
                SENT = 0;
                MOVED = 0;
                command(102);
                assert_eq!(playback_tick(), 350);
                for i in 0..runs {
                    CURSOR = Point { x: 500, y: 500 };
                    CLOCK = START;
                    let gap = 10000 / speed;
                    assert_eq!(playback_tick(), gap);
                    CLOCK += gap as u64;
                    assert_eq!(playback_tick(), gap);
                    CLOCK += gap as u64;
                    assert_eq!(playback_tick(), if i + 1 < runs { 250 } else { u32::MAX });
                }
                assert!(
                    MODE == 0
                        && SENT == 4 * runs as usize
                        && MOVED == runs as usize
                        && BUTTONS == 0
                        && KEYS[65] == 0
                );
            }
        }
        REPEAT = 0;
        SPEED = 100;
        command(102);
        CLOCK = START + 200;
        assert_eq!(playback_tick(), 250);
        CLOCK = START + 100;
        playback_tick();
        assert!(KEYS[65] != 0);
        command(103);
        assert!(MODE == 0 && KEYS[65] == 0);
        let before = SENT;
        CLOCK += 500;
        playback_tick();
        assert!(SENT == before);
        command(101);
        COUNT = MAX;
        playback_tick();
        assert!(MODE == 0);
        command(101);
        CLOCK += MAX_MS as u64;
        playback_tick();
        assert!(MODE == 0);

        // Hybrid: signed movement survives a locked pointer at (0,0), button
        // transitions and wheels stay in packet order, and anchors are explicit.
        release_hooks();
        HYBRID = true;
        CURSOR = Point { x: 0, y: 0 };
        RAW_OK = false;
        let old_count = COUNT;
        command(101);
        assert!(MODE == 0 && COUNT == old_count && !RAW_REGISTERED);
        RAW_OK = true;
        command(101);
        assert!(MODE == 1 && MACRO_HYBRID && RAW_REGISTERED && MOUSE_HOOK == 0);
        RAW_PACKET.header.kind = 0;
        RAW_PACKET.header.size = 48;
        RAW_PACKET.header.device = 2;
        RAW_PACKET.mouse.dx = -35;
        RAW_PACKET.mouse.dy = 21;
        CLOCK += 10;
        raw_message(1, CURSOR, GetTickCount());
        assert!(
            COUNT == 2 && event(0).kind == POSITION_ANCHOR && event(0).a == 0 && event(0).b == 0
        );
        assert!(event(1).kind == RELATIVE_MOVE && event(1).a == -35 && event(1).b == 21);
        RAW_PACKET.mouse.dx = 14;
        RAW_PACKET.mouse.dy = -5;
        RAW_PACKET.mouse.buttons = 1;
        CLOCK += 1;
        raw_message(1, CURSOR, GetTickCount());
        assert!(COUNT == 4 && event(2).kind == RELATIVE_MOVE && event(3).kind == 0x201);
        RAW_PACKET.mouse.dx = 0;
        RAW_PACKET.mouse.dy = 0;
        RAW_PACKET.mouse.buttons = 2 | 1024;
        RAW_PACKET.mouse.button_data = (-120i16) as u16;
        CLOCK += 5;
        raw_message(1, CURSOR, GetTickCount());
        assert!(
            COUNT == 6
                && event(4).kind == 0x202
                && event(5).kind == 0x20a
                && (event(5).c >> 16) as i16 == -120
        );
        let before = COUNT;
        RAW_PACKET.header.device = 0;
        raw_message(1, CURSOR, GetTickCount());
        assert!(COUNT == before);
        RAW_PACKET.header.device = 2;
        RAW_PACKET.mouse.flags = 1;
        RAW_PACKET.mouse.buttons = 0;
        raw_message(1, Point { x: -100, y: 200 }, GetTickCount());
        assert!(event(before).kind == 0x200 && event(before).a == -100);
        // A new relative burst anchors to the last observed absolute pixel.
        CLOCK += 150;
        RAW_PACKET.mouse.flags = 0;
        RAW_PACKET.mouse.dx = 9;
        raw_message(1, Point { x: -92, y: 200 }, GetTickCount());
        assert!(event(before + 1).kind == POSITION_ANCHOR && event(before + 1).a == -100);
        assert!(event(before + 2).kind == RELATIVE_MOVE);
        command(103);
        assert!(MODE == 0 && RAW_REGISTERED && REMOVALS == 0 && REGISTRATIONS == 2);
        assert!(event(COUNT - 1).kind == POSITION_ANCHOR && event(COUNT - 1).a == -92);
        let count = COUNT;
        raw_message(1, CURSOR, GetTickCount());
        assert!(COUNT == count);
        let moved = MOVED;
        assert!(dispatch_event(event(1)));
        assert!(
            MOVED == moved
                && LAST_MOUSE.flags == 0x2001
                && LAST_MOUSE.dx == -35
                && LAST_MOUSE.dy == 21
        );
        CURSOR = Point { x: 29, y: 71 };
        assert!(dispatch_event(event(0)) && CURSOR.x == 0 && CURSOR.y == 0);
        let file =
            std::env::temp_dir().join(format!("MacroTask-hybrid-{}.loop", std::process::id()));
        let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        transfer(path.as_ptr(), true);
        let blob = std::fs::read(&file).unwrap();
        assert_eq!(&blob[0..4], b"LOP3");
        HYBRID = false;
        MACRO_HYBRID = false;
        transfer(path.as_ptr(), false);
        assert!(!HYBRID && MACRO_HYBRID && COUNT == count && event(1).a == -35);
        let mut malformed = blob.clone();
        malformed[3] = b'1';
        std::fs::write(&file, malformed).unwrap();
        let original = EVENTS;
        transfer(path.as_ptr(), false);
        assert!(EVENTS == original && COUNT == count && MACRO_HYBRID);
        transfer(path.as_ptr(), true);
        assert_eq!(blob, std::fs::read(&file).unwrap());
        let mut legacy = blob[..8].to_vec();
        legacy[3] = b'2';
        legacy.extend_from_slice(&blob[16..]);
        std::fs::write(&file, &legacy).unwrap();
        transfer(path.as_ptr(), false);
        assert!(MACRO_HYBRID && !HAS_DURATION && COUNT == count);
        transfer(path.as_ptr(), true);
        assert_eq!(legacy, std::fs::read(&file).unwrap());
        std::fs::write(&file, &blob).unwrap();
        transfer(path.as_ptr(), false);
        assert!(HAS_DURATION && MACRO_HYBRID && COUNT == count);
        std::fs::remove_file(file).unwrap();

        // Exercise the real scheduler for hybrid loops and emergency-stop
        // held-input cleanup, not only individual event dispatch.
        REPEAT = 2;
        SPEED = 100;
        let sent = SENT;
        command(102);
        for run in 0..2 {
            CURSOR = Point { x: 400, y: -300 };
            CLOCK = START + 1000;
            assert_eq!(playback_tick(), if run == 0 { 250 } else { u32::MAX });
            assert!(CURSOR.x == -92 && CURSOR.y == 200 && BUTTONS == 0);
        }
        assert!(MODE == 0 && SENT - sent == 12);
        REPEAT = 1;
        command(102);
        CLOCK = START + 11;
        assert_eq!(playback_tick(), 5);
        assert!(BUTTONS == 1);
        command(103);
        assert!(MODE == 0 && BUTTONS == 0 && LAST_MOUSE.flags == 4);
        let sent = SENT;
        CLOCK += 500;
        assert_eq!(playback_tick(), u32::MAX);
        assert!(SENT == sent);

        // Boundary regression: registration takes time, a first device packet
        // is posted during setup, and F8 arrives ahead of the queued tail.
        // Exercise tick-counter wraparound by placing the session near 2^32.
        release_hooks();
        REGISTER_DELAY = 7;
        assert!(prepare_capture());
        REGISTER_DELAY = 0;
        CLOCK = (u32::MAX as u64) - 3;
        let base = CLOCK;
        let tick = |offset: u64| (base + offset) as u32;
        HYBRID = true;
        CURSOR = Point { x: 10, y: 10 };
        OWN_POINT_X = 10;
        command(101);
        assert!(MODE == 1 && CLOCK == base);
        println!("Simulated registration cost: 7 ms before; 0 ms on armed activation");
        CLOCK = base + 7;
        RAW_PACKET.mouse.flags = 0;
        RAW_PACKET.mouse.buttons = 0;
        RAW_PACKET.mouse.dx = 3;
        RAW_PACKET.mouse.dy = -4;
        raw_message(1, Point { x: 10, y: 10 }, tick(1)); // UI packet: excluded
        raw_message(1, Point { x: 13, y: 6 }, tick(2)); // first external packet
        assert!(COUNT == 2 && event(0).kind == POSITION_ANCHOR && event(0).a == 10);
        assert!(
            event(1).kind == RELATIVE_MOVE
                && event(1).a == 3
                && event(1).b == -4
                && event(1).t == 2
        );
        OWN_POINT_X = i32::MIN;
        raw_message(1, CURSOR, tick(0).wrapping_sub(1)); // stale previous-session packet
        assert!(COUNT == 2);
        CLOCK = base + 25;
        k.time = tick(25);
        key_hook(0, 0, &k as *const _ as L); // callback newer than queued F8
        assert!(COUNT == 3);
        QUEUE[0] = QueuedPacket {
            tick: tick(10),
            point: Point { x: 20, y: 6 },
            dx: 7,
            dy: 0,
            buttons: 0,
        };
        QUEUE[1] = QueuedPacket {
            tick: tick(19),
            point: Point { x: 20, y: 6 },
            dx: 0,
            dy: 0,
            buttons: 1,
        };
        QUEUE[2] = QueuedPacket {
            tick: tick(20),
            point: Point { x: 20, y: 6 },
            dx: 0,
            dy: 0,
            buttons: 2,
        };
        QUEUE[3] = QueuedPacket {
            tick: tick(21),
            point: Point { x: 120, y: 6 },
            dx: 100,
            dy: 0,
            buttons: 0,
        };
        QUEUE_LEN = 4;
        QUEUE_INDEX = 0;
        let cleaned = RAW_CLEANED;
        end_record_at(tick(20));
        assert!(STOPPING && MODE == 1 && RAW_REGISTERED);
        complete_recording();
        assert!(MODE == 0 && !STOPPING && RAW_REGISTERED && DURATION == 20);
        assert!(
            COUNT == 6 && event(2).kind == RELATIVE_MOVE && event(2).a == 7 && event(2).t == 10
        );
        assert!(event(3).kind == 0x201 && event(3).t == 19);
        assert!(event(4).kind == 0x202 && event(4).t == 20);
        assert!(event(5).kind == POSITION_ANCHOR && event(5).a == 20 && event(5).t == 20);
        assert!(QUEUE_INDEX == 4 && RAW_CLEANED == cleaned + 4);
        // An unavailable initial cursor position must not eat the first delta.
        CURSOR_OK = false;
        command(101);
        RAW_PACKET.mouse.dx = -8;
        RAW_PACKET.mouse.dy = 9;
        RAW_PACKET.mouse.buttons = 0;
        raw_message(1, Point { x: 50, y: 60 }, GetTickCount());
        assert!(COUNT == 2 && event(0).kind == RELATIVE_MOVE && event(0).a == -8);
        assert!(event(1).kind == POSITION_ANCHOR);
        command(103);
        CURSOR_OK = true;

        // Desktop/keyboard-only macro must retain time before the first action
        // and after the last, including across repetition and emergency stop.
        HYBRID = false;
        command(101);
        CLOCK += 12;
        k.time = GetTickCount();
        key_hook(0, 0, &k as *const _ as L);
        CLOCK += 488;
        command(103);
        assert!(MODE == 0 && COUNT == 1 && event(0).t == 12 && DURATION == 500);
        REPEAT = 2;
        SPEED = 100;
        command(102);
        CLOCK = START;
        assert_eq!(playback_tick(), 12);
        CLOCK += 12;
        assert_eq!(playback_tick(), 488);
        assert!(MODE == 2 && KEYS[65] != 0);
        CLOCK += 488;
        assert_eq!(playback_tick(), 250);
        assert!(KEYS[65] == 0);
        CLOCK = START + 12;
        assert_eq!(playback_tick(), 488);
        command(103);
        assert!(MODE == 0 && KEYS[65] == 0);

        // Play itself doubles as Stop, and playing while recording is ignored.
        command(102);
        assert!(MODE == 2);
        command(102);
        assert!(MODE == 0);
        HYBRID = false;
        command(101);
        command(102);
        assert!(MODE == 1);
        command(101);
        assert!(MODE == 0);

        // Global shortcut configuration is tested with stub registration,
        // never by installing real keyboard hooks or hijacking user keys.
        BINDINGS = [0x252, 0x478, 0x179]; // Ctrl+R, Alt+F9, Shift+F10
        BLOCK_HOTKEY = 103;
        assert!(!register_shortcuts(BINDINGS) && !STOP_HOTKEY);
        unregister_shortcuts();
        BLOCK_HOTKEY = 0;
        assert!(register_shortcuts(BINDINGS) && STOP_HOTKEY && HOTKEYS);
        assert!(REGISTERED_KEYS == [0x52, 0x78, 0x79] && REGISTERED_MODS == [2, 1, 4]);
        assert!(valid_hotkey_message(101, (0x52 << 16) | 2));
        assert!(!valid_hotkey_message(101, (0x77 << 16) | 0));
        DIALOG = true;
        assert!(!valid_hotkey_message(101, (0x52 << 16) | 2));
        DIALOG = false;
        reset_capture_keys();
        MODIFIERS = 0;
        assert!(!allow_capture_key(0x52, true)); // release of starting chord
        assert!(allow_capture_key(0x52, false) && allow_capture_key(0x52, true));
        MODIFIERS = 2;
        assert!(!allow_capture_key(0x52, false) && !allow_capture_key(0x52, true));
        assert!(would_trigger_shortcut(0x52));
        MODIFIERS = 0;
        assert!(!would_trigger_shortcut(0x52));
        write(
            EVENTS,
            Event {
                t: 0,
                kind: 1,
                a: 0x52,
                b: 0,
                c: 0,
            },
        );
        COUNT = 1;
        assert!(!macro_uses_shortcut());
        write(
            EVENTS,
            Event {
                t: 0,
                kind: 1,
                a: 0x11,
                b: 0,
                c: 0,
            },
        );
        write(
            EVENTS.add(1),
            Event {
                t: 1,
                kind: 1,
                a: 0x52,
                b: 0,
                c: 0,
            },
        );
        COUNT = 2;
        assert!(macro_uses_shortcut());
        command(102);
        assert!(MODE == 0); // unsafe shortcut collision does not play
        unregister_shortcuts();
        assert!(!STOP_HOTKEY && !HOTKEYS && REGISTERED_KEYS == [0; 3]);
        for (keys, shared_id) in [([0x77, 0x78, 0x77], 101), ([0x77, 0x78, 0x78], 102)] {
            BINDINGS = keys;
            assert!(register_shortcuts(keys) && STOP_HOTKEY && HOTKEYS);
            assert!(REGISTERED_KEYS == [0x77, 0x78, 0]);
            assert!(valid_hotkey_message(
                shared_id,
                (keys[(shared_id - 101) as usize] as isize) << 16
            ));
            assert!(!valid_hotkey_message(103, (keys[2] as isize) << 16));
            unregister_shortcuts();
            BLOCK_HOTKEY = shared_id as i32;
            assert!(!register_shortcuts(keys) && !STOP_HOTKEY);
            unregister_shortcuts();
            BLOCK_HOTKEY = 0;
        }
        BINDINGS = DEFAULT_BINDINGS;
        // Exercise actual UI WM_COMMAND and native hotkey dispatch, including
        // a first key callback that overtakes WM_HOTKEY and same-tick raw input.
        release_hooks();
        HYBRID = true;
        assert!(prepare_capture());
        assert!(register_shortcuts(BINDINGS));
        CLOCK += 100;
        let begin = CLOCK;
        OWN_POINT_X = 10;
        CURSOR = Point { x: 10, y: 10 };
        RAW_PACKET.mouse.flags = 0;
        RAW_PACKET.mouse.dx = 0;
        RAW_PACKET.mouse.dy = 0;
        RAW_PACKET.mouse.buttons = 2;
        super::ui::wnd(MAIN, 0x111, 101, 0);
        assert!(MODE == 1 && CLOCK == begin);
        raw_message(1, CURSOR, GetTickCount()); // activation release is over UI
        assert!(COUNT == 0);
        k.time = GetTickCount();
        k.vk = 65;
        k.flags = 0;
        key_hook(0, 0, &k as *const _ as L);
        RAW_PACKET.mouse.buttons = 0;
        RAW_PACKET.mouse.dx = 3;
        raw_message(1, Point { x: 13, y: 10 }, GetTickCount());
        assert!(
            COUNT == 3 && event(0).kind == 1 && event(0).t == 0 && event(2).kind == RELATIVE_MOVE
        );
        command(103);
        CLOCK += 10;
        let mut start = KeyboardHook {
            vk: 0x77,
            scan: 0,
            flags: 0,
            time: GetTickCount(),
            extra: 0,
        };
        key_hook(0, 0, &start as *const _ as L);
        assert!(MODE == 1 && COUNT == 0);
        k.time = GetTickCount();
        key_hook(0, 0, &k as *const _ as L);
        start.flags = 0x80;
        key_hook(0, 0, &start as *const _ as L);
        raw_message(1, Point { x: 16, y: 10 }, GetTickCount());
        assert!(COUNT == 3 && event(0).a == 65 && event(0).t == 0);
        hotkey_message(101, 0x77 << 16, start.time);
        assert!(MODE == 1 && COUNT == 3); // duplicate posted message is not Stop
        CLOCK += 10;
        hotkey_message(103, 0x79 << 16, GetTickCount());
        complete_recording();
        assert!(MODE == 0);
        // A delayed duplicate Record message after Stop cannot reopen capture.
        CLOCK += 100;
        start.time = GetTickCount();
        start.flags = 0;
        key_hook(0, 0, &start as *const _ as L);
        assert!(MODE == 1);
        start.flags = 0x80;
        key_hook(0, 0, &start as *const _ as L);
        CLOCK += 1;
        hotkey_message(103, 0x79 << 16, GetTickCount());
        complete_recording();
        hotkey_message(101, 0x77 << 16, start.time);
        assert!(MODE == 0);
        let count = COUNT;
        key_hook(0, 0, &k as *const _ as L);
        raw_message(1, CURSOR, GetTickCount());
        assert!(COUNT == count); // never retain idle input
                                 // A later key overtakes mouse packets queued immediately after start.
                                 // Preserve the earlier mouse deadline, equal-tick packet order, and
                                 // a distinct stop pause rather than compressing them to the key time.
        CLOCK += 10;
        command(101);
        let origin = CLOCK;
        CLOCK = origin + 17;
        k.time = GetTickCount();
        key_hook(0, 0, &k as *const _ as L);
        raw_message(1, Point { x: 18, y: 10 }, (origin + 2) as u32);
        CLOCK = origin + 41;
        command(103);
        assert!(DURATION == 41 && event(0).kind == POSITION_ANCHOR && event(0).t == 2);
        assert!(event(1).kind == RELATIVE_MOVE && event(1).t == 2);
        assert!(event(2).kind == 1 && event(2).t == 17);
        assert!(event(COUNT - 1).t == 41);
        // A toolbar packet just before Stop must not replace the last external
        // cursor anchor, even though the pointer has returned to our UI.
        command(101);
        CLOCK += 3;
        raw_message(1, Point { x: 23, y: 10 }, GetTickCount());
        CLOCK += 5;
        raw_message(1, Point { x: 10, y: 10 }, GetTickCount());
        command(103);
        assert!(
            event(COUNT - 1).kind == POSITION_ANCHOR
                && event(COUNT - 1).a == 23
                && event(COUNT - 1).t == 8
        );
        for speed in [50, 100, 200, 400] {
            assert!(scaled_time(17, speed) * speed as u64 >= 1700);
            assert!(scaled_time(41, speed) >= scaled_time(17, speed));
        }
        // Non-divisible deadlines at every speed, both sides of a loop.
        COUNT = 4;
        DURATION = 83;
        HAS_DURATION = true;
        MACRO_HYBRID = false;
        for (i, (t, kind)) in [(1, 0x201), (13, 0x202), (31, 0x201), (39, 0x202)]
            .into_iter()
            .enumerate()
        {
            write(
                EVENTS.add(i),
                Event {
                    t,
                    kind,
                    a: 30,
                    b: 30,
                    c: 0,
                },
            );
        }
        for speed in [50, 100, 200, 400] {
            SPEED = speed;
            REPEAT = 2;
            command(102);
            assert!(MODE == 2);
            let mut expected = SENT;
            for pass in 0..2 {
                let origin = START;
                CLOCK = origin - 1;
                assert_eq!(playback_tick(), 1);
                assert!(SENT == expected);
                for t in [1, 13, 31, 39] {
                    CLOCK = origin + scaled_time(t, speed) - 1;
                    playback_tick();
                    assert!(SENT == expected);
                    CLOCK += 1;
                    playback_tick();
                    expected += 1;
                    assert!(SENT == expected);
                }
                CLOCK = origin + scaled_time(83, speed) - 1;
                assert_eq!(playback_tick(), 1);
                assert!(MODE == 2);
                CLOCK += 1;
                assert_eq!(playback_tick(), if pass == 0 { 250 } else { u32::MAX });
            }
            assert!(MODE == 0 && BUTTONS == 0);
        }
        super::tray::tray_regression();
        release_hooks();
        unregister_shortcuts();
        OWN_POINT_X = i32::MIN;
        CURSOR = Point { x: 30, y: 30 };
        super::clicker::scheduler_regression(|delta| CLOCK += delta, || SENT);
    }
}

// Explicit desktop smoke test. No clicks, keys, hooks or file access.
#[test]
#[ignore = "briefly moves and restores the physical pointer"]
fn physical_pixel_roundtrip() {
    extern "system" {
        fn GetAsyncKeyState(vk: i32) -> i16;
    }
    unsafe {
        let mut original = Point { x: 0, y: 0 };
        assert_ne!(win32::GetPhysicalCursorPos(&mut original), 0);
        let mut result = Vec::new();
        let mut moved = false;
        let mut failure = None;
        for (x, y) in [(91, 83), (517, 311), (246, 389), (91, 83), (517, 311)] {
            if [1, 2, 4, 5, 6].iter().any(|&k| GetAsyncKeyState(k) < 0) {
                break;
            }
            let mut p = Point { x: 0, y: 0 };
            if win32::SetPhysicalCursorPos(x, y) == 0 {
                failure = Some(std::io::Error::last_os_error());
                break;
            }
            moved = true;
            if win32::GetPhysicalCursorPos(&mut p) == 0 {
                break;
            }
            result.push(((x, y), (p.x, p.y)));
        }
        if moved {
            assert_ne!(win32::SetPhysicalCursorPos(original.x, original.y), 0);
        }
        assert!(
            failure.is_none(),
            "Windows cursor positioning failed: {failure:?}"
        );
        println!("{result:?}");
        assert_eq!(result.len(), 5);
        for (expected, observed) in result {
            assert_eq!(expected, observed);
        }
    }
}

// Optional wall-clock diagnostic. The actual scheduler and Windows wait API
// are used; SendInput, pointer and clock origin are controlled by the harness.
// Run alone with --ignored --exact checks::wall_clock_scheduler_probe.
#[test]
#[ignore = "wall-clock diagnostic; no physical input"]
fn wall_clock_scheduler_probe() {
    use std::time::Instant;
    unsafe {
        if EVENTS.is_null() {
            EVENTS = allocate_events();
        }
        assert!(!EVENTS.is_null());
        MODE = 0;
        COUNT = 4;
        HAS_DURATION = true;
        MACRO_HYBRID = false;
        DURATION = 125;
        REPEAT = 1;
        STOP_HOTKEY = true;
        for (i, (t, kind)) in [(1, 0x201), (19, 0x202), (47, 0x201), (83, 0x202)]
            .into_iter()
            .enumerate()
        {
            write(
                EVENTS.add(i),
                Event {
                    t,
                    kind,
                    a: 30,
                    b: 30,
                    c: 0,
                },
            );
        }
        let mut errors = Vec::new();
        for speed in [50, 100, 200, 400] {
            SPEED = speed;
            for _ in 0..3 {
                CLOCK = 0;
                let real = Instant::now();
                let before = SENT;
                command(102);
                assert!(MODE == 2);
                let origin = START as f64;
                let mut index = 0;
                let deadlines = [1, 19, 47, 83];
                while MODE == 2 {
                    CLOCK = real.elapsed().as_millis() as u64;
                    let wait = playback_tick();
                    let actual = real.elapsed().as_secs_f64() * 1000.0 - origin;
                    while index < SENT - before {
                        assert!(index < 4);
                        errors.push(actual - deadlines[index] as f64 * 100.0 / speed as f64);
                        index += 1;
                    }
                    if MODE == 2 && wait != 0 && wait != u32::MAX {
                        win32::MsgWaitForMultipleObjectsEx(0, null(), wait, 0x04ff, 4);
                    }
                    assert!(real.elapsed().as_secs() < 5);
                }
                assert_eq!(index, 4);
            }
        }
        errors.sort_by(|a, b| a.total_cmp(b));
        let mut abs: Vec<f64> = errors.iter().map(|x| x.abs()).collect();
        abs.sort_by(|a, b| a.total_cmp(b));
        println!("playback dispatch n={} min_signed_ms={:.3} p95_abs_ms={:.3} median_abs_ms={:.3} max_signed_ms={:.3}",errors.len(),errors[0],abs[(abs.len()-1)*95/100],abs[abs.len()/2],errors[errors.len()-1]);
        let mut stops = Vec::new();
        SPEED = 100;
        for _ in 0..20 {
            command(102);
            CLOCK = START + 1;
            playback_tick();
            assert!(BUTTONS == 1);
            let start = Instant::now();
            command(103);
            stops.push(start.elapsed().as_secs_f64() * 1e6);
            assert!(MODE == 0 && BUTTONS == 0);
        }
        stops.sort_by(|a, b| a.total_cmp(b));
        println!(
            "stop handler n=20 median_us={:.3} p95_us={:.3}",
            stops[10], stops[18]
        );
    }
}

#[test]
#[ignore = "wall-clock diagnostic; no physical input"]
fn wall_clock_clicker_probe() {
    unsafe {
        CURSOR = Point { x: 30, y: 30 };
        OWN_POINT_X = i32::MIN;
        super::clicker::wall_probe(|time| CLOCK = time, || SENT);
    }
}
