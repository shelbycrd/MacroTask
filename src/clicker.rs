use super::*;

// The clicker owns a modal native panel and reuses the main wait scheduler.
// No worker thread, spin loop, recorded input, or automatic start.
const MAGIC: u32 = 0x31434d54;
const HOTKEY_ID: i32 = 301;
const DEFAULT: Config = Config {
    interval: 100,
    count: 10,
    button: 0,
    double: false,
    fixed: false,
    shortcut: 0x75,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Config {
    interval: u32,
    count: u32,
    button: u32,
    double: bool,
    fixed: bool,
    shortcut: u16,
}
impl Config {
    fn valid(self, keys: [u16; 3]) -> bool {
        (10..=3_600_000).contains(&self.interval)
            && self.count <= 1_000_000
            && self.button < 3
            && valid_binding(self.shortcut)
            && !keys.contains(&self.shortcut)
    }
    fn words(self) -> [u32; 7] {
        [
            MAGIC,
            self.interval,
            self.count,
            self.button,
            self.double as u32,
            self.fixed as u32,
            self.shortcut as u32,
        ]
    }
    fn decode(w: [u32; 7], keys: [u16; 3]) -> Option<Self> {
        if w[0] != MAGIC || w[4] > 1 || w[5] > 1 || w[6] > 0xffff {
            return None;
        }
        let c = Self {
            interval: w[1],
            count: w[2],
            button: w[3],
            double: w[4] != 0,
            fixed: w[5] != 0,
            shortcut: w[6] as u16,
        };
        c.valid(keys).then_some(c)
    }
}
pub(super) static mut CLICKER: H = 0;
static mut CLASS: bool = false;
static mut CONFIG: Config = DEFAULT;
static mut ACTIVE_KEY: u16 = 0;
static mut FIELDS: [H; 7] = [0; 7]; // interval, units, button, type, position, count, shortcut
static mut GO: H = 0;
static mut SAVE: H = 0;
static mut NOTE: H = 0;
pub(super) static mut CLICKER_ERROR: bool = false;
static mut DONE: u32 = 0;
static mut NEXT: u64 = 0;
static mut NEXT_STATUS: u64 = 0;
static mut LOCKED: Option<Point> = None;
static mut ACCURATE_TIMER: bool = false;
static mut PAUSED: bool = false;

fn next_deadline(previous: u64, actual: u64, interval: u32) -> u64 {
    // Maintain cadence on minor scheduling jitter; never burst missed clicks.
    let next = previous + interval as u64;
    if next <= actual {
        actual + interval as u64
    } else {
        next
    }
}
unsafe fn note(text: *const u16) {
    CLICKER_ERROR = false;
    SetWindowTextW(NOTE, text);
    InvalidateRect(NOTE, null(), 1);
}
unsafe fn error_note(text: *const u16) {
    note(text);
    CLICKER_ERROR = true;
    InvalidateRect(NOTE, null(), 1);
}

unsafe fn set_count_text(prefix: &[u8]) {
    let mut buf = [0u16; 64];
    let mut len = 0;
    for &c in prefix {
        buf[len] = c as u16;
        len += 1;
    }
    let mut value = DONE;
    let mut digits = [0u16; 10];
    let mut n = 0;
    loop {
        digits[n] = (48 + value % 10) as u16;
        n += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        buf[len] = digits[i];
        len += 1;
    }
    for &c in b" actions" {
        buf[len] = c as u16;
        len += 1;
    }
    note(buf.as_ptr());
}
unsafe fn set_number(h: H, mut n: u32) {
    let mut chars = [0u16; 11];
    let mut i = 10;
    loop {
        i -= 1;
        chars[i] = (48 + n % 10) as u16;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    SetWindowTextW(h, chars.as_ptr().add(i));
}
unsafe fn number(h: H) -> Option<u32> {
    let mut buf = [0u16; 12];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), 12);
    if n <= 0 || n >= 11 {
        return None;
    }
    let mut value = 0u32;
    for &c in &buf[..n as usize] {
        if !(48..=57).contains(&c) {
            return None;
        }
        value = value.checked_mul(10)?.checked_add((c - 48) as u32)?;
    }
    Some(value)
}
unsafe fn selected(h: H) -> Option<u32> {
    let n = SendMessageW(h, 0x147, 0, 0); // CB_GETCURSEL
    if n < 0 {
        None
    } else {
        Some(n as u32)
    }
}
unsafe fn fields() -> Option<Config> {
    let units = selected(FIELDS[1])?;
    let interval = number(FIELDS[0])?.checked_mul(if units == 1 { 1000 } else { 1 })?;
    let c = Config {
        interval,
        count: number(FIELDS[5])?,
        button: selected(FIELDS[2])?,
        double: selected(FIELDS[3])? == 1,
        fixed: selected(FIELDS[4])? == 1,
        shortcut: SendMessageW(FIELDS[6], 0x402, 0, 0) as u16 & 0x07ff,
    };
    c.valid(BINDINGS).then_some(c)
}
unsafe fn bind(key: u16) -> bool {
    if ACTIVE_KEY == key {
        return true;
    }
    if ACTIVE_KEY != 0 {
        win32::UnregisterHotKey(CLICKER, HOTKEY_ID);
        ACTIVE_KEY = 0;
    }
    if win32::RegisterHotKey(
        CLICKER,
        HOTKEY_ID,
        0x4000 | windows_mods(key),
        (key & 255) as u32,
    ) != 0
    {
        ACTIVE_KEY = key;
        true
    } else {
        false
    }
}
unsafe fn apply(force_save: bool) -> bool {
    let Some(c) = fields() else {
        error_note(w!("Invalid values or shortcut collision."));
        return false;
    };
    if !bind(c.shortcut) {
        error_note(w!("Shortcut unavailable. Choose another."));
        return false;
    }
    // Starting again with unchanged settings needs no disk access or flush.
    if !force_save && c == CONFIG {
        return true;
    }
    let mut path = [0u16; 1024];
    if !config_path_with(&mut path, b"MacroTask.clicker.settings\0")
        || !save_words(&path, &c.words())
    {
        error_note(w!("Settings could not be saved."));
        return false;
    }
    CONFIG = c;
    note(w!("Settings saved. Ready."));
    true
}
unsafe fn controls(enabled: bool) {
    // Keep Start/Stop and window close available throughout a run.
    for h in FIELDS {
        EnableWindow(h, enabled as i32);
    }
    EnableWindow(SAVE, enabled as i32);
    SetWindowTextW(GO, if enabled { w!("Start") } else { w!("Stop") });
    InvalidateRect(GO, null(), 0);
}
unsafe fn start() {
    if MODE != 0 || CLICKER == 0 || !apply(false) {
        return;
    }
    if ACTIVE_KEY == 0 {
        return;
    }
    DONE = 0;
    LOCKED = None;
    PAUSED = false;
    NEXT = now() + 500;
    NEXT_STATUS = NEXT;
    MODE = 3;
    ACCURATE_TIMER = timeBeginPeriod(1) == 0;
    controls(false);
    note(w!("Starting in 0.5 s - move cursor"));
}
pub(super) unsafe fn stop_clicker(text: *const u16) {
    if MODE != 3 {
        return;
    }
    MODE = 0;
    LOCKED = None;
    PAUSED = false;
    if ACCURATE_TIMER {
        timeEndPeriod(1);
        ACCURATE_TIMER = false;
    }
    controls(true);
    if text.is_null() {
        set_count_text(b"Stopped | ");
    } else {
        error_note(text);
    }
}
fn mouse_input(flags: u32) -> Input {
    Input {
        kind: 0,
        data: InputData {
            mouse: MouseInput {
                dx: 0,
                dy: 0,
                data: 0,
                flags,
                time: 0,
                extra: 0,
            },
        },
    }
}
unsafe fn emit_click(button: u32, double: bool) -> bool {
    let (down, up) = match button {
        0 => (2, 4),
        1 => (8, 16),
        _ => (32, 64),
    };
    let items = [
        mouse_input(down),
        mouse_input(up),
        mouse_input(down),
        mouse_input(up),
    ];
    let n = if double { 4 } else { 2 };
    let sent = SendInput(n, items.as_ptr(), size_of::<Input>() as i32);
    if sent == n {
        true
    } else {
        if sent % 2 != 0 {
            if !send_mouse(up, 0) {
                send_mouse(up, 0);
            }
        }
        false
    }
}
pub(super) unsafe fn clicker_tick() -> u32 {
    if MODE != 3 {
        return u32::MAX;
    }
    let n = now();
    if n < NEXT {
        return (NEXT - n).min(1000) as u32;
    }
    let mut point = Point { x: 0, y: 0 };
    if GetPhysicalCursorPos(&mut point) == 0 {
        stop_clicker(w!("Cursor unavailable - stopped"));
        return u32::MAX;
    }
    // Pause over our controls, including in fixed mode, so the user can
    // reach Stop without a cursor warp or an accidental restart.
    let actual_root = GetAncestor(WindowFromPhysicalPoint(point), 2);
    if actual_root == MAIN || actual_root == CLICKER || (SETTINGS != 0 && actual_root == SETTINGS) {
        if !PAUSED {
            note(w!("Paused over MacroTask - move cursor"));
            PAUSED = true;
        }
        NEXT = n + 50;
        return 50;
    }
    if CONFIG.fixed {
        if let Some(p) = LOCKED {
            point = p;
        } else {
            LOCKED = Some(point);
        }
    }
    let root = GetAncestor(WindowFromPhysicalPoint(point), 2);
    if root == 0 || root == MAIN || root == CLICKER || root == SETTINGS {
        stop_clicker(w!("Own window / no target - stopped"));
        return u32::MAX;
    }
    if CONFIG.fixed && !position_exact(point.x, point.y) {
        stop_clicker(w!("Fixed position unavailable - stopped"));
        return u32::MAX;
    }
    if [1, 2, 4, 5, 6].iter().any(|&k| GetAsyncKeyState(k) < 0)
        || !emit_click(CONFIG.button, CONFIG.double)
    {
        stop_clicker(w!("Input blocked or mouse held - stopped"));
        return u32::MAX;
    }
    DONE = DONE.saturating_add(1);
    if CONFIG.count != 0 && DONE >= CONFIG.count {
        stop_clicker(null());
        set_count_text(b"Completed | ");
        return u32::MAX;
    }
    if PAUSED || n >= NEXT_STATUS {
        PAUSED = false;
        set_count_text(b"Clicking | ");
        NEXT_STATUS = n + 100;
    }
    NEXT = next_deadline(NEXT, now(), CONFIG.interval);
    NEXT.saturating_sub(now()).min(1000) as u32
}
pub(super) unsafe fn clicker_emergency(id: W, data: L) -> bool {
    if CLICKER != 0 {
        if MODE == 3 && registered_hotkey_message(id, data) && hotkey_action(BINDINGS, 3, id) == 103
        {
            stop_clicker(null());
        }
        return true; // macro commands never run behind clicker
    }
    false
}
unsafe fn combo(id: i32, x: i32, y: i32, width: i32, items: &[*const u16], sel: u32) -> H {
    let h = control_on(
        CLICKER,
        w!("COMBOBOX"),
        w!(""),
        id,
        x,
        y,
        width,
        130,
        0x00210003,
    );
    for &item in items {
        SendMessageW(h, 0x143, 0, item as L);
    }
    SendMessageW(h, 0x14e, sel as W, 0);
    h
}
pub(super) unsafe fn open_clicker() {
    if MODE != 0 || DIALOG || CLICKER != 0 {
        return;
    }
    if !CLASS {
        if InitCommonControlsEx(&CommonControls {
            size: 8,
            classes: 0x40,
        }) == 0
        {
            return;
        }
        let cls = WndClass {
            style: 0,
            proc: Some(clicker_wnd),
            cls_extra: 0,
            wnd_extra: 0,
            inst: INST,
            icon: LoadIconW(INST, 101usize as *const u16),
            cursor: LoadCursorW(0, 32512usize as *const u16),
            bg: PANEL_BRUSH,
            menu: null(),
            class: w!("MacroTaskClicker"),
        };
        if RegisterClassW(&cls) == 0 {
            status(w!("Could not open Auto Clicker"));
            return;
        }
        CLASS = true;
    }
    let mut path = [0u16; 1024];
    let mut data = [0u32; 7];
    CONFIG = if config_path_with(&mut path, b"MacroTask.clicker.settings\0")
        && read_words(&path, &mut data)
    {
        Config::decode(data, BINDINGS).unwrap_or(DEFAULT)
    } else {
        DEFAULT
    };
    // A changed macro binding may collide with the default; pick an unused F-key.
    let keys = BINDINGS;
    if !CONFIG.valid(keys) {
        for key in 0x70..=0x7a {
            if !keys.contains(&key) {
                CONFIG.shortcut = key;
                break;
            }
        }
    }
    CLICKER = owned_panel(
        w!("MacroTaskClicker"),
        w!("MacroTask - Auto Clicker"),
        328,
        316,
    );
    if CLICKER == 0 {
        status(w!("Could not open Auto Clicker"));
        return;
    }
    let label = |text, y| control_on(CLICKER, w!("STATIC"), text, 0, 16, y, 112, 26, 0x200);
    let edit =
        |id, x, y, width| control_on(CLICKER, w!("EDIT"), w!(""), id, x, y, width, 27, 0x00810080);
    label(w!("Interval"), 16);
    FIELDS[0] = edit(311, 132, 16, 100);
    let seconds = CONFIG.interval >= 1000 && CONFIG.interval % 1000 == 0;
    set_number(
        FIELDS[0],
        if seconds {
            CONFIG.interval / 1000
        } else {
            CONFIG.interval
        },
    );
    FIELDS[1] = combo(312, 240, 16, 72, &[w!("ms"), w!("s")], seconds as u32);
    label(w!("Mouse button"), 52);
    FIELDS[2] = combo(
        313,
        132,
        52,
        180,
        &[w!("Left"), w!("Right"), w!("Middle")],
        CONFIG.button,
    );
    label(w!("Click type"), 88);
    FIELDS[3] = combo(
        314,
        132,
        88,
        180,
        &[w!("Single"), w!("Double")],
        CONFIG.double as u32,
    );
    label(w!("Position"), 124);
    FIELDS[4] = combo(
        315,
        132,
        124,
        180,
        &[w!("Current cursor"), w!("Fixed at first click")],
        CONFIG.fixed as u32,
    );
    label(w!("Count (0 = inf)"), 160);
    FIELDS[5] = edit(316, 132, 160, 180);
    set_number(FIELDS[5], CONFIG.count);
    label(w!("Start / Stop key"), 196);
    FIELDS[6] = control_on(
        CLICKER,
        w!("msctls_hotkey32"),
        w!(""),
        317,
        132,
        196,
        180,
        27,
        0x00810000,
    );
    SendMessageW(FIELDS[6], 0x401, CONFIG.shortcut as W, 0);
    GO = control_on(
        CLICKER,
        w!("BUTTON"),
        w!("Start"),
        302,
        16,
        236,
        144,
        36,
        0x1000b,
    );
    SAVE = control_on(
        CLICKER,
        w!("BUTTON"),
        w!("Save settings"),
        303,
        168,
        236,
        144,
        36,
        0x1000b,
    );
    NOTE = control_on(CLICKER, w!("STATIC"), w!(""), 304, 16, 282, 296, 28, 0);
    SendMessageW(NOTE, 0x30, font_for(NOTE, 1) as W, 1);
    let fields = FIELDS;
    if fields.contains(&0) || GO == 0 || SAVE == 0 || NOTE == 0 {
        DestroyWindow(CLICKER);
        return;
    }
    DIALOG = true;
    EnableWindow(MAIN, 0);
    if bind(CONFIG.shortcut) {
        note(w!("Ready | Start or shortcut; Esc stops"));
    } else {
        error_note(w!("Shortcut unavailable. Choose another."));
    }
    ShowWindow(CLICKER, 5);
    SetFocus(FIELDS[0]);
}
pub(super) unsafe fn close_clicker() {
    if CLICKER != 0 {
        stop_clicker(null());
        DestroyWindow(CLICKER);
    }
}
pub(super) unsafe fn clicker_escape() {
    if MODE == 3 {
        stop_clicker(null());
    } else {
        close_clicker();
    }
}
unsafe extern "system" fn clicker_wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
        0x02e0 => {
            dpi_changed(h, wparam, l);
            0
        }
        0x2b if l != 0 => {
            draw_button(&*(l as *const DrawItem));
            1
        }
        0x138 | 0x135 => control_colors(wparam as H, l, false),
        0x133 => control_colors(wparam as H, l, true),
        0x111 if wparam >> 16 == 0 => {
            match wparam & 0xffff {
                302 => {
                    if MODE == 3 {
                        stop_clicker(null());
                    } else {
                        start();
                    }
                }
                303 if MODE == 0 => {
                    apply(true);
                }
                _ => {}
            }
            0
        }
        0x312
            if wparam == HOTKEY_ID as W
                && ACTIVE_KEY != 0
                && (l as u32 >> 16) == (ACTIVE_KEY & 255) as u32
                && (l as u32 & 7) == windows_mods(ACTIVE_KEY) =>
        {
            if MODE == 3 {
                stop_clicker(null());
            } else if GetForegroundWindow() != CLICKER || GetFocus() != FIELDS[6] {
                start();
            }
            0
        }
        0x10 => {
            close_clicker();
            0
        }
        2 => {
            if CLICKER == h {
                stop_clicker(null());
                if ACTIVE_KEY != 0 {
                    win32::UnregisterHotKey(h, HOTKEY_ID);
                    ACTIVE_KEY = 0;
                }
                CLICKER = 0;
                DIALOG = false;
                EnableWindow(MAIN, 1);
                refresh();
                ready();
            }
            0
        }
        _ => DefWindowProcW(h, m, wparam, l),
    }
}

#[cfg(test)]
#[test]
fn clicker_preferences_and_deadlines() {
    assert_eq!(
        Config::decode(DEFAULT.words(), DEFAULT_BINDINGS),
        Some(DEFAULT)
    );
    assert!(!Config {
        shortcut: 0x77,
        ..DEFAULT
    }
    .valid(DEFAULT_BINDINGS));
    assert!(!Config {
        interval: 9,
        ..DEFAULT
    }
    .valid(DEFAULT_BINDINGS));
    assert!(!Config {
        count: 1_000_001,
        ..DEFAULT
    }
    .valid(DEFAULT_BINDINGS));
    assert_eq!(next_deadline(100, 102, 10), 110);
    assert_eq!(next_deadline(100, 130, 10), 140); // no catch-up bursts
    use std::os::windows::ffi::OsStrExt;
    let dir = std::env::temp_dir().join(format!("MacroTask-clicker-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("MacroTask.clicker.settings");
    let mut path = [0u16; 1024];
    for (i, c) in file.as_os_str().encode_wide().enumerate() {
        path[i] = c;
    }
    let configured = Config {
        interval: 1250,
        count: 11,
        button: 2,
        double: true,
        fixed: true,
        shortcut: 0x74,
    };
    unsafe {
        assert!(save_words(&path, &configured.words()));
        let mut words = [0u32; 7];
        assert!(read_words(&path, &mut words));
        assert_eq!(Config::decode(words, DEFAULT_BINDINGS), Some(configured));
        words[4] = 2;
        assert!(Config::decode(words, DEFAULT_BINDINGS).is_none());
    }
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

// Runs inside checks' single mutable-state test with a simulated clock and
// SendInput stand-ins. No physical clicks, timers, or keyboard hooks.
#[cfg(test)]
pub(super) unsafe fn scheduler_regression(mut advance: impl FnMut(u64), sent: impl Fn() -> usize) {
    assert!(MODE == 0);
    CLICKER = 42;
    DIALOG = true;
    CONFIG = Config {
        interval: 10,
        count: 3,
        button: 2,
        double: true,
        ..DEFAULT
    };
    DONE = 0;
    NEXT = now() + 500;
    NEXT_STATUS = NEXT;
    MODE = 3;
    LOCKED = None;
    let before = sent();
    start_record();
    start_play();
    assert!(MODE == 3);
    assert_eq!(clicker_tick(), 500);
    assert_eq!(sent(), before);
    advance(499);
    assert_eq!(clicker_tick(), 1);
    assert_eq!(sent(), before);
    advance(1);
    assert_eq!(clicker_tick(), 10);
    assert_eq!(sent(), before + 4);
    advance(10);
    assert_eq!(clicker_tick(), 10);
    assert_eq!(sent(), before + 8);
    advance(10);
    assert_eq!(clicker_tick(), u32::MAX);
    assert_eq!(MODE as u32, 0);
    assert_eq!(sent(), before + 12);
    CONFIG = Config {
        count: 0,
        ..DEFAULT
    };
    MODE = 3;
    DONE = 0;
    NEXT = now();
    clicker_tick();
    assert_eq!(sent(), before + 14);
    clicker_wnd(CLICKER, 0x111, 302, 0); // actual Stop button command path
    advance(1000);
    assert_eq!(clicker_tick(), u32::MAX);
    assert_eq!(sent(), before + 14);
    DIALOG = false;
    CLICKER = 0;
}

#[cfg(test)]
pub(super) unsafe fn wall_probe(mut set_clock: impl FnMut(u64), sent: impl Fn() -> usize) {
    use std::time::Instant;
    CLICKER = 42;
    DIALOG = true;
    for interval in [10, 100, 250] {
        CONFIG = Config {
            interval,
            count: 8,
            ..DEFAULT
        };
        DONE = 0;
        NEXT = 100;
        NEXT_STATUS = NEXT;
        MODE = 3;
        LOCKED = None;
        ACCURATE_TIMER = timeBeginPeriod(1) == 0;
        let clock = Instant::now();
        let before = sent();
        let mut times = Vec::new();
        while MODE == 3 {
            set_clock(clock.elapsed().as_millis() as u64);
            let wait = clicker_tick();
            let count = (sent() - before) / 2;
            if count > times.len() {
                times.push(clock.elapsed().as_secs_f64() * 1000.0);
            }
            if MODE == 3 && wait > 0 && wait != u32::MAX {
                win32::MsgWaitForMultipleObjectsEx(0, null(), wait, 0x04ff, 4);
            }
            assert!(clock.elapsed().as_secs() < 5);
        }
        assert_eq!(times.len(), 8);
        let intervals: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
        let mean = intervals.iter().sum::<f64>() / intervals.len() as f64;
        let max = intervals
            .iter()
            .map(|x| (x - interval as f64).abs())
            .fold(0.0, f64::max);
        println!("clicker interval={interval} ms n=7 mean_ms={mean:.3} max_abs_error_ms={max:.3}");
    }
    DIALOG = false;
    CLICKER = 0;
}
