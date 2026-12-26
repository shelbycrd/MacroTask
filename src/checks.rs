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
pub(super) unsafe fn now() -> u64 {
    CLOCK
}
pub(super) unsafe fn SendInput(_: u32, inp: *const Input, _: i32) -> u32 {
    SENT += 1;
    if (*inp).kind == 0 {
        LAST_MOUSE = (*inp).data.mouse;
    }
    1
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
    1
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
pub(super) fn WindowFromPhysicalPoint(_: Point) -> H {
    1
}
pub(super) fn GetAncestor(_: H, _: u32) -> H {
    1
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
fn reject_reserved_keys_and_invalid_fields() {
    unsafe {
        let key = Event {
            kind: 1,
            t: 8,
            a: 65,
            b: 30,
            c: 0,
        };
        assert!(valid(key, 7, false));
        for a in [0, 119, 120, 121, 255] {
            assert!(!valid(Event { a, ..key }, 0, false));
        }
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

// All mutable state is exercised in one test, on one thread.
#[test]
fn record_store_replay_and_interrupt() {
    unsafe {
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
        let k = KeyboardHook {
            vk: 65,
            scan: 30,
            flags: 0,
            time: 0,
            extra: 0,
        };
        let m = MouseHook {
            pt: Point { x: -7, y: 22 },
            data: 0,
            flags: 0,
            time: 0,
            extra: 0,
        };
        let kp = &k as *const _ as L;
        let mp = &m as *const _ as L;
        key_hook(0, 0, kp);
        assert!(COUNT == 0);
        DIALOG = true;
        command(101);
        assert!(MODE == 0);
        DIALOG = false;
        command(101);
        assert!(MODE == 1);
        CLOCK = 100;
        key_hook(0, 0, kp);
        CLOCK = 200;
        mouse_hook(0, 0x201, mp);
        command(101);
        assert!(
            MODE == 0
                && COUNT == 2
                && event(1).a == -7
                && event(0).t == 100
                && KEY_HOOK == 0
                && MOUSE_HOOK == 0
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
        assert_eq!(data.len(), 48);
        COUNT = 0;
        transfer(path.as_ptr(), false);
        assert!(COUNT == 2 && event(1).t == 200);
        transfer(path.as_ptr(), true);
        assert_eq!(data, std::fs::read(&file).unwrap());
        let original = EVENTS;
        for offset in [0, 4, 12, 28, 48, 49] {
            let mut bad = data.clone();
            match offset {
                48 => bad.push(1),
                49 => {
                    bad.pop();
                }
                28 => bad[28] = 0,
                _ => bad[offset] = 255,
            }
            std::fs::write(&file, bad).unwrap();
            transfer(path.as_ptr(), false);
            assert!(EVENTS == original && COUNT == 2);
        }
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
        assert!(MODE == 0 && !RAW_REGISTERED && REMOVALS == 1 && REGISTRATIONS == 2);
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
        assert_eq!(&blob[0..4], b"LOP2");
        HYBRID = false;
        MACRO_HYBRID = false;
        transfer(path.as_ptr(), false);
        assert!(HYBRID && MACRO_HYBRID && COUNT == count && event(1).a == -35);
        let mut malformed = blob.clone();
        malformed[3] = b'1';
        std::fs::write(&file, malformed).unwrap();
        let original = EVENTS;
        transfer(path.as_ptr(), false);
        assert!(EVENTS == original && COUNT == count && MACRO_HYBRID);
        transfer(path.as_ptr(), true);
        assert_eq!(blob, std::fs::read(&file).unwrap());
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
