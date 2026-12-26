use super::*;
#[no_mangle]
pub unsafe extern "system" fn macrotask_entry() -> ! {
    INST = GetModuleHandleW(null());
    let mut freq = 0;
    if QueryPerformanceFrequency(&mut freq) == 0 || freq <= 0 {
        ExitProcess(1);
    }
    FREQ = freq;
    let c = WndClass {
        style: 0,
        proc: Some(wnd),
        cls_extra: 0,
        wnd_extra: 0,
        inst: INST,
        icon: LoadIconW(0, 32512usize as *const u16),
        cursor: LoadCursorW(0, 32512usize as *const u16),
        bg: 16,
        menu: null(),
        class: w!("MacroTaskWindow"),
    };
    if RegisterClassW(&c) == 0 {
        ExitProcess(2);
    }
    let mut bounds = Rect {
        left: 0,
        top: 0,
        right: 308,
        bottom: 94,
    };
    if AdjustWindowRectEx(&mut bounds, 0x00c80000, 0, 8) == 0 {
        ExitProcess(3);
    }
    MAIN = CreateWindowExW(
        8,
        w!("MacroTaskWindow"),
        w!("MacroTask"),
        0x00c80000,
        0x80000000u32 as i32,
        0x80000000u32 as i32,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
        0,
        0,
        INST,
        null_mut(),
    );
    if MAIN == 0 {
        ExitProcess(3);
    }
    init_controls();
    let a = RegisterHotKey(MAIN, 101, 0x4000, 0x77);
    let b = RegisterHotKey(MAIN, 102, 0x4000, 0x78);
    let c = RegisterHotKey(MAIN, 103, 0x4000, 0x79);
    STOP_HOTKEY = c != 0;
    HOTKEYS = a != 0 && b != 0 && c != 0;
    refresh();
    ShowWindow(MAIN, 5);
    UpdateWindow(MAIN);
    if !HOTKEYS {
        DIALOG = true;
        MessageBoxW(MAIN,w!("One or more hotkeys are unavailable. If F10 is unavailable, playback is disabled for safety."),w!("MacroTask"),0x30);
        DIALOG = false;
    }
    let mut msg: Msg = core::mem::zeroed();
    loop {
        let mut budget = 128;
        while budget > 0 && PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 {
            budget -= 1;
            if msg.message == 0x12 {
                ExitProcess(0);
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let wait = playback_tick();
        MsgWaitForMultipleObjectsEx(0, null(), wait, 0x04ff, 4);
    }
}
