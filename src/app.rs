use super::*;
#[no_mangle]
pub unsafe extern "system" fn macrotask_entry() -> ! {
    let startup = startup_mode();
    if !single_instance(startup) {
        ExitProcess(0);
    }
    INST = GetModuleHandleW(null());
    let mut freq = 0;
    if QueryPerformanceFrequency(&mut freq) == 0 || freq <= 0 {
        ExitProcess(1);
    }
    FREQ = freq;
    // Establish a physical screen coordinate space before creating any HWNDs.
    // PMv2 is preferred; PMv1 is the fallback on earlier Windows 10 builds.
    if SetProcessDpiAwarenessContext(-4) == 0 {
        SetProcessDpiAwarenessContext(-3);
    }
    init_theme();
    let c = WndClass {
        style: 0,
        proc: Some(wnd),
        cls_extra: 0,
        wnd_extra: 0,
        inst: INST,
        icon: LoadIconW(INST, 101usize as *const u16),
        cursor: LoadCursorW(0, 32512usize as *const u16),
        bg: PANEL_BRUSH,
        menu: null(),
        class: w!("MacroTaskWindow"),
    };
    if RegisterClassW(&c) == 0 {
        ExitProcess(2);
    }
    let mut bounds = Rect {
        left: 0,
        top: 0,
        right: MAIN_WIDTH,
        bottom: MAIN_HEIGHT,
    };
    if !adjust_bounds(&mut bounds, 0x00ca0000, 8, GetDpiForSystem()) {
        ExitProcess(3);
    }
    load_settings();
    MAIN = CreateWindowExW(
        if PINNED { 8 } else { 0 },
        w!("MacroTaskWindow"),
        w!("MacroTask"),
        0x00ca0000,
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
    if window_dpi(MAIN) != GetDpiForSystem() {
        let mut r = Rect {
            left: 0,
            top: 0,
            right: MAIN_WIDTH,
            bottom: MAIN_HEIGHT,
        };
        if adjust_bounds(
            &mut r,
            0x00ca0000,
            if PINNED { 8 } else { 0 },
            window_dpi(MAIN),
        ) {
            SetWindowPos(MAIN, 0, 0, 0, r.right - r.left, r.bottom - r.top, 0x16);
        }
    }
    style_window(MAIN);
    init_controls();
    init_tray();
    // No hooks/hotkeys or macro activation while launched in the tray.
    if !startup || !startup_hide() {
        register_shortcuts(BINDINGS);
        prepare_capture();
        refresh();
        ShowWindow(MAIN, 5);
        UpdateWindow(MAIN);
        ready();
        if startup {
            status(w!("Tray unavailable - opened normally"));
        }
    }
    let mut msg: Msg = core::mem::zeroed();
    loop {
        let mut budget = 128;
        while budget > 0 && PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 {
            budget -= 1;
            if msg.message == 0x12 {
                release_instance();
                ExitProcess(0);
            }
            if msg.message == 0x312 && msg.hwnd == MAIN {
                hotkey_message(msg.w, msg.l, msg.time);
                if STOPPING {
                    complete_recording();
                }
                continue;
            }
            if BUILDER != 0 && msg.message == 0x100 && msg.w == 0x1b {
                builder_escape();
                continue;
            }
            if EDITOR != 0 && msg.message == 0x100 && msg.w == 0x1b {
                close_editor();
                continue;
            }
            if SETTINGS != 0 && msg.message == 0x100 && msg.w == 0x1b {
                close_settings();
                continue;
            }
            if CLICKER != 0 && msg.message == 0x100 && msg.w == 0x1b {
                clicker_escape();
                continue;
            }
            if msg.message == 0x100
                && msg.w == 9
                && IsDialogMessageW(
                    if BUILDER != 0 {
                        BUILDER
                    } else if EDITOR != 0 {
                        EDITOR
                    } else if CLICKER != 0 {
                        CLICKER
                    } else if SETTINGS != 0 {
                        SETTINGS
                    } else {
                        MAIN
                    },
                    &mut msg,
                ) != 0
            {
                continue;
            }
            // MSG.pt is the cursor snapshot when this packet was posted, not
            // the potentially newer cursor position when we handle it.
            if msg.message == 0xff && msg.hwnd == MAIN {
                if MODE == 1 {
                    raw_message(msg.l, msg.pt, msg.time);
                }
                // DefWindowProc still performs required raw-input cleanup;
                // idle input does not need translation or window dispatch.
                DefWindowProcW(msg.hwnd, msg.message, msg.w, msg.l);
                if STOPPING {
                    complete_recording();
                }
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if STOPPING {
                complete_recording();
            }
        }
        let wait = playback_tick().min(clicker_tick()).min(builder_tick());
        MsgWaitForMultipleObjectsEx(0, null(), wait, 0x04ff, 4);
    }
}
