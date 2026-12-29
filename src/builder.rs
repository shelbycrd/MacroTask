//! Native editor, file handling and scheduling for Macro Builder.
use super::*;
use crate::{builder_native::*, workflow::*};

pub(super) static mut BUILDER: H = 0;
static mut REGISTERED: bool = false;
static mut EDIT: H = 0;
static mut INSERT: H = 0;
static mut LOG: H = 0;
static mut PARAMETERS: H = 0;
static mut LOAD_LINE: H = 0;
static mut APPLY_LINE: H = 0;
static mut REVERT: H = 0;
static mut BUTTONS_UI: [H; 13] = [0; 13];
static mut WORK: *mut u16 = null_mut();
static mut SAVED: *mut u16 = null_mut();
const PATH_CAP: usize = 1024;
static mut DIRECTORY_LEN: usize = 0;
static mut CODE: *mut Program = null_mut();
static mut LEN: usize = 0;
static mut SAVED_LEN: usize = 0;
static mut ENGINE: Machine = Machine::new();
static mut DESKTOP: Desktop = Desktop::new();
static mut RUNNING: bool = false;
static mut PAUSED: bool = false;
static mut PAUSE_WANTED: bool = false;
static mut ONE_STEP: bool = false;
static mut PAUSED_AT: u64 = 0;
static mut NEXT: u64 = 0;
static mut CAPTURE_STAGE: u8 = 0;
static mut FIRST: Point = Point { x: 0, y: 0 };

const HEADER: [u16; 22] = [
    0xfeff, 77, 97, 99, 114, 111, 84, 97, 115, 107, 32, 87, 111, 114, 107, 102, 108, 111, 119, 32,
    49, 10,
];
const EXAMPLE:&[u8]=b"# Set the exact title of a disposable test window.\r\ntarget \"Untitled - Notepad\"\r\ndelay 500\r\ntype \"Hello from Macro Builder\"\r\n";
const TEMPLATES: &[(*const u16, *const u16)] = &[
    (w!("Mouse / Click"), w!("click 40 40 1\r\n")),
    (w!("Mouse / Move"), w!("move 40 40\r\n")),
    (w!("Mouse / Scroll"), w!("scroll 40 40 -1\r\n")),
    (w!("Keyboard / Press key"), w!("key 65\r\n")),
    (w!("Keyboard / Type text"), w!("type \"Hello\"\r\n")),
    (w!("Timing / Delay"), w!("delay 500\r\n")),
    (w!("Flow / Loop"), w!("loop 3\r\n  delay 500\r\nend\r\n")),
    (
        w!("Flow / If and else"),
        w!("if var 0 1\r\n  delay 500\r\nelse\r\n  delay 100\r\nend\r\n"),
    ),
    (w!("Flow / Set variable"), w!("set 0 1\r\n")),
    (w!("Flow / Add to variable"), w!("add 0 1\r\n")),
    (
        w!("Flow / Define routine"),
        w!("routine 0\r\n  delay 500\r\nend\r\n"),
    ),
    (w!("Flow / Call routine"), w!("call 0\r\n")),
    (
        w!("Screen / If pixel"),
        w!("if pixel 40 40 FFFFFF 5\r\n  delay 500\r\nend\r\n"),
    ),
    (
        w!("Screen / If image"),
        w!("if image 0 0 0 160 160 5\r\n  delay 500\r\nend\r\n"),
    ),
    (
        w!("Screen / Wait for image"),
        w!("waitimg 0 0 0 160 160 5 3000\r\n"),
    ),
    (
        w!("Screen / Click image"),
        w!("clickimg 0 0 0 160 160 5 3000\r\n"),
    ),
    (
        w!("Window / Select and focus"),
        w!("target \"Exact window title\"\r\n"),
    ),
    (
        w!("Workflow / Play recording"),
        w!("macro \"recording.loop\"\r\n"),
    ),
];

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(h: H, text: *const u16, title: *const u16, flags: u32) -> i32;
}

unsafe fn read_editor() -> usize {
    GetWindowTextW(EDIT, WORK, (TEXT_LIMIT + 1) as i32).max(0) as usize
}
unsafe fn work(n: usize) -> &'static mut [u16] {
    core::slice::from_raw_parts_mut(WORK, n)
}
unsafe fn mark_saved(n: usize) {
    core::ptr::copy_nonoverlapping(WORK, SAVED, n + 1);
    SAVED_LEN = n;
}
unsafe fn can_replace() -> bool {
    let n = read_editor();
    (n == SAVED_LEN && work(n) == core::slice::from_raw_parts(SAVED, n))
        || MessageBoxW(
            BUILDER,
            w!("Discard the unsaved workflow changes?"),
            w!("Macro Builder"),
            0x134,
        ) == 6
}

unsafe fn log(line: u16, message: &[u8]) {
    if LOG == 0 {
        return;
    }
    let mut output = [0u16; 128];
    let mut n = 0;
    if line != 0 {
        for &c in b"Line " {
            output[n] = c as u16;
            n += 1;
        }
        n += number(line as i32, &mut output[n..]);
        output[n] = 58;
        output[n + 1] = 32;
        n += 2;
    }
    for &c in message.iter().take(120 - n) {
        output[n] = c as u16;
        n += 1;
    }
    output[n] = 0;
    if SendMessageW(LOG, 0x18b, 0, 0) >= 8 {
        SendMessageW(LOG, 0x182, 0, 0);
    }
    let last = SendMessageW(LOG, 0x180, 0, output.as_ptr() as L);
    if last >= 0 {
        SendMessageW(LOG, 0x197, last as W, 0);
    }
}
fn number(value: i32, out: &mut [u16]) -> usize {
    let n = value.unsigned_abs();
    let mut i = 0;
    if value < 0 {
        out[0] = 45;
        i = 1;
    }
    let mut div = 1;
    while n / div >= 10 {
        div *= 10;
    }
    while div != 0 {
        out[i] = 48 + ((n / div) % 10) as u16;
        i += 1;
        div /= 10;
    }
    i
}
unsafe fn refresh_builder() {
    for (i, h) in BUTTONS_UI.into_iter().enumerate() {
        let enabled = match i {
            9 => !RUNNING || PAUSED,
            10 => RUNNING && !PAUSED,
            11 => RUNNING,
            12 => !RUNNING || PAUSED,
            _ => !RUNNING && CAPTURE_STAGE == 0,
        };
        EnableWindow(h, enabled as i32);
    }
    EnableWindow(INSERT, (!RUNNING && CAPTURE_STAGE == 0) as i32);
    for h in [PARAMETERS, LOAD_LINE, APPLY_LINE, REVERT] {
        EnableWindow(h, (!RUNNING && CAPTURE_STAGE == 0) as i32);
    }
    SendMessageW(EDIT, 0x00cf, RUNNING as W, 0);
    SetWindowTextW(BUTTONS_UI[9], if PAUSED { w!("Resume") } else { w!("Run") });
    SetWindowTextW(
        BUTTONS_UI[10],
        if PAUSE_WANTED {
            w!("Cancel pause")
        } else {
            w!("Pause")
        },
    );
}
unsafe fn select_line(line: u16) {
    let start = SendMessageW(EDIT, 0x00bb, (line - 1) as W, 0);
    if start >= 0 {
        let len = SendMessageW(EDIT, 0x00c1, start as W, 0);
        SendMessageW(EDIT, 0x00b1, start as W, start + len);
        SendMessageW(EDIT, 0x00b7, 0, 0);
    }
}
unsafe fn compile_editor() -> bool {
    LEN = read_editor();
    match compile(work(LEN), &mut *CODE) {
        Ok(()) => true,
        Err(line) => {
            log(line, b"Invalid command, parameters, reference or block");
            select_line(line);
            false
        }
    }
}
unsafe fn begin(step: bool) {
    if RUNNING {
        if !PAUSED {
            return;
        }
        if !(*addr_of_mut!(DESKTOP)).resume() {
            log(0, b"Could not restore target focus");
            return;
        }
        (*addr_of_mut!(ENGINE)).shift(now().saturating_sub(PAUSED_AT));
        NEXT = now();
        PAUSED = false;
        ONE_STEP = step;
        log(0, if step { b"Stepping" } else { b"Resumed" });
    } else {
        if !STOP_HOTKEY {
            log(0, b"Stop shortcut unavailable. Check Settings.");
            return;
        }
        if !compile_editor() {
            return;
        }
        ENGINE = Machine::new();
        RUNNING = true;
        ONE_STEP = step;
        NEXT = now() + 350;
        log(0, if step { b"Stepping" } else { b"Started" });
    }
    refresh_builder();
}
pub(super) unsafe fn stop_builder(message: &[u8]) {
    if !RUNNING {
        return;
    }
    RUNNING = false;
    (*addr_of_mut!(ENGINE)).cancel();
    PAUSED = false;
    PAUSE_WANTED = false;
    ONE_STEP = false;
    let released = (*addr_of_mut!(DESKTOP)).cleanup();
    log(0, message);
    if !released {
        log(0, b"Input release blocked. Check held keys/buttons.");
    }
    refresh_builder();
}
unsafe fn park() {
    PAUSED = true;
    PAUSE_WANTED = false;
    PAUSED_AT = now();
    log(0, b"Paused");
    refresh_builder();
}
pub(super) unsafe fn builder_tick() -> u32 {
    if CAPTURE_STAGE != 0 {
        return capture_tick();
    }
    if !RUNNING || PAUSED {
        return u32::MAX;
    }
    if PAUSE_WANTED && !(*addr_of_mut!(DESKTOP)).holding() {
        park();
        return u32::MAX;
    }
    let n = now();
    if n < NEXT {
        return (NEXT - n) as u32;
    }
    // One command or one bounded piece of a long command per message cycle.
    let pc = ENGINE.pc;
    let program = &*CODE;
    let mut adapter = Adapter {
        desktop: &mut *addr_of_mut!(DESKTOP),
        source: work(LEN),
        refs: &program.refs,
        directory: core::slice::from_raw_parts(SAVED.add(TEXT_LIMIT + 1), DIRECTORY_LEN),
    };
    match (*addr_of_mut!(ENGINE)).tick(program, &mut adapter, n) {
        Outcome::Complete => stop_builder(b"Completed"),
        Outcome::Wait(ms) => {
            NEXT = n + ms as u64;
            return NEXT.saturating_sub(now()) as u32;
        }
        Outcome::Error(line, message) => {
            log(line, message);
            select_line(line);
            stop_builder(b"Stopped on error");
        }
        Outcome::Progress => {
            let line = program.code[pc].line;
            if ONE_STEP || ENGINE.stepped <= 10 || ENGINE.stepped % 25 == 0 {
                log(line, b"Executed");
            }
            if ENGINE.pc >= program.len {
                stop_builder(b"Completed");
            } else if (ONE_STEP || PAUSE_WANTED) && !(*addr_of_mut!(DESKTOP)).holding() {
                select_line(program.code[ENGINE.pc].line);
                park();
            } else {
                NEXT = now();
                return 0;
            }
        }
    }
    u32::MAX
}

unsafe fn set_directory(path: &[u16]) {
    DIRECTORY_LEN = path.iter().rposition(|&c| c == 92).map_or(0, |i| i + 1);
    core::ptr::copy_nonoverlapping(path.as_ptr(), SAVED.add(TEXT_LIMIT + 1), DIRECTORY_LEN);
}
unsafe fn filepath(save: bool, name: &mut [u16; 1024]) -> bool {
    let mut f: OpenFile = core::mem::zeroed();
    f.size = size_of::<OpenFile>() as u32;
    f.owner = BUILDER;
    f.file = name.as_mut_ptr();
    f.max_file = 1024;
    f.filter = w!("Macro Builder workflow (*.mtw)\0*.mtw\0");
    f.default_ext = w!("mtw");
    f.flags = 0x80000 | 0x800 | 0x4 | 0x8 | if save { 2 } else { 0x1000 };
    let ok = if save {
        GetSaveFileNameW(&mut f)
    } else {
        GetOpenFileNameW(&mut f)
    };
    if ok == 0 && CommDlgExtendedError() != 0 {
        log(0, b"File dialog failed");
    }
    ok != 0
}
unsafe fn file(save: bool) {
    if RUNNING || (!save && !can_replace()) || (save && !compile_editor()) {
        return;
    }
    let name = &mut *addr_of_mut!(PATH);
    name.fill(0);
    if !filepath(save, name) || BUILDER == 0 {
        return;
    }
    if save {
        let n = name.iter().position(|&c| c == 0).unwrap_or(1024);
        if n + 5 >= 1024 {
            log(0, b"File path too long");
            return;
        }
        let mut tmp = *name;
        tmp[n..n + 5].copy_from_slice(&wide::<5>(b".new\0"));
        // CREATE_NEW keeps an existing sibling file intact.
        let h = CreateFileW(tmp.as_ptr(), 0x40000000, 0, null_mut(), 1, 0x80, 0);
        if h == -1 {
            log(0, b"Cannot create temporary workflow file");
            return;
        }
        let ok = write_exact(h, HEADER.as_ptr().cast(), (HEADER.len() * 2) as u32)
            && write_exact(h, WORK.cast(), (LEN * 2) as u32)
            && FlushFileBuffers(h) != 0;
        CloseHandle(h);
        if ok && MoveFileExW(tmp.as_ptr(), name.as_ptr(), 0x9) != 0 {
            mark_saved(LEN);
            set_directory(&name[..n]);
            log(0, b"Workflow saved");
        } else {
            DeleteFileW(tmp.as_ptr());
            log(0, b"Save failed");
        }
    } else {
        let h = CreateFileW(name.as_ptr(), 0x80000000, 1, null_mut(), 3, 0x80, 0);
        if h == -1 {
            log(0, b"Cannot open workflow");
            return;
        }
        let mut header = [0u16; HEADER.len()];
        let mut n = 0u32;
        let ok = read_exact(h, header.as_mut_ptr().cast(), (HEADER.len() * 2) as u32)
            && header == HEADER
            && ReadFile(
                h,
                WORK.cast(),
                (TEXT_LIMIT * 2 + 1) as u32,
                &mut n,
                null_mut(),
            ) != 0
            && n % 2 == 0
            && n <= (TEXT_LIMIT * 2) as u32;
        CloseHandle(h);
        if !ok {
            log(0, b"Invalid version, encoding or workflow size");
            return;
        }
        let len = n as usize / 2;
        if let Err(line) = compile(work(len), &mut *CODE) {
            log(line, b"Invalid workflow. Current draft kept.");
            return;
        }
        let extra = work(len)
            .iter()
            .enumerate()
            .filter(|(i, c)| **c == 10 && (*i == 0 || read(WORK.add(*i - 1)) != 13))
            .count();
        if len + extra > TEXT_LIMIT {
            log(
                0,
                b"Workflow exceeds editor size after normalizing line endings",
            );
            return;
        }
        let mut dest = len + extra;
        write(WORK.add(dest), 0);
        for i in (0..len).rev() {
            let c = read(WORK.add(i));
            dest -= 1;
            write(WORK.add(dest), c);
            if c == 10 && (i == 0 || read(WORK.add(i - 1)) != 13) {
                dest -= 1;
                write(WORK.add(dest), 13);
            }
        }
        SetWindowTextW(EDIT, WORK);
        let n = read_editor();
        mark_saved(n);
        set_directory(&name[..name.iter().position(|&c| c == 0).unwrap_or(PATH_CAP)]);
        log(0, b"Workflow opened. Review it before Run.");
    }
}

static mut EDIT_LINE: L = -1;
unsafe fn edit_parameters(apply: bool) {
    let line = if apply {
        EDIT_LINE
    } else {
        SendMessageW(EDIT, 0xc9, usize::MAX, 0)
    };
    if line < 0 {
        log(0, b"Choose Edit line again after modifying the workflow");
        return;
    }
    let start = SendMessageW(EDIT, 0xbb, line as W, 0);
    if start < 0 {
        return;
    }
    let len = SendMessageW(EDIT, 0xc1, start as W, 0);
    if len > 1000 {
        log(0, b"Edit this long line directly in the workflow");
        return;
    }
    if apply {
        let n = GetWindowTextW(PARAMETERS, WORK, 1001).max(0) as usize;
        if read_editor_length() + n > TEXT_LIMIT + len as usize {
            log(0, b"Workflow size limit reached");
            return;
        }
        SendMessageW(EDIT, 0xb1, start as W, start + len);
        SendMessageW(EDIT, 0xc2, 1, WORK as L);
        SetFocus(EDIT);
    } else {
        let n = read_editor();
        let end = (start + len) as usize;
        if end > n {
            return;
        }
        write(WORK.add(end), 0);
        SetWindowTextW(PARAMETERS, WORK.add(start as usize));
        EDIT_LINE = line;
        SetFocus(PARAMETERS);
        SendMessageW(PARAMETERS, 0xb1, 0, -1);
    }
}
unsafe fn read_editor_length() -> usize {
    SendMessageW(EDIT, 0x000e, 0, 0).max(0) as usize
}

unsafe fn insert() {
    let choice = SendMessageW(INSERT, 0x0147, 0, 0) as usize;
    let Some(&(_, text)) = TEMPLATES.get(choice) else {
        return;
    };
    let line = SendMessageW(EDIT, 0x00c9, usize::MAX, 0);
    let index = SendMessageW(EDIT, 0x00bb, line as W, 0);
    if index >= 0 {
        SendMessageW(EDIT, 0x00b1, index as W, index);
        SendMessageW(EDIT, 0x00c2, 1, text as L);
        SetFocus(EDIT);
    }
}

unsafe fn line_edit(action: usize) {
    let n = read_editor();
    if n == 0 {
        return;
    }
    let mut a = 0u32;
    let mut b = 0u32;
    SendMessageW(EDIT, 0x00b0, addr_of_mut!(a) as W, addr_of_mut!(b) as L);
    let s = work(n);
    let start = s[..(a as usize).min(n)]
        .iter()
        .rposition(|&c| c == 10)
        .map_or(0, |x| x + 1);
    let from = if b > a { b as usize - 1 } else { b as usize }.min(n);
    let end = s[from..]
        .iter()
        .position(|&c| c == 10)
        .map_or(n, |x| from + x + 1);
    if start == end {
        return;
    }
    // Work with whole lines. If a final line lacks a newline, normalize it
    // before a duplication or reorder so commands can't be merged.
    if action != 501 && !s.ends_with(&[10]) {
        if n + 2 > TEXT_LIMIT {
            return;
        }
        SendMessageW(EDIT, 0x00b1, n, n as L);
        SendMessageW(EDIT, 0x00c2, 1, w!("\r\n") as L);
        SendMessageW(EDIT, 0x00b1, a as W, b as L);
        line_edit(action);
        return;
    }
    let (left, right, split) = match action {
        501 => (start, end, start),
        502 if n + end - start <= TEXT_LIMIT => (end, end, start),
        503 if start > 0 => (
            s[..start - 1]
                .iter()
                .rposition(|&c| c == 10)
                .map_or(0, |x| x + 1),
            end,
            start,
        ),
        504 if end < n => (
            start,
            s[end..]
                .iter()
                .position(|&c| c == 10)
                .map_or(n, |x| end + x + 1),
            end,
        ),
        _ => return,
    };
    if action == 502 {
        core::ptr::copy(WORK.add(split), WORK, end - start);
        write(WORK.add(end - start), 0);
    } else if action == 501 {
        write(WORK, 0);
    } else {
        s[left..right].rotate_left(split - left);
        core::ptr::copy(WORK.add(left), WORK, right - left);
        write(WORK.add(right - left), 0);
    }
    SendMessageW(EDIT, 0x00b1, left, right as L);
    SendMessageW(EDIT, 0x00c2, 1, WORK as L);
    SetFocus(EDIT);
}

unsafe fn start_capture() {
    if RUNNING || CAPTURE_STAGE != 0 {
        return;
    }
    if MessageBoxW(BUILDER,w!("After OK, hold the cursor over the top-left pixel at 3 seconds, then the bottom-right at 6 seconds. Maximum 24 x 24 pixels."),w!("Capture reference"),0x41)!=1 {return;}
    CAPTURE_STAGE = 1;
    NEXT = now() + 3000;
    ShowWindow(BUILDER, 0);
}
unsafe fn capture_tick() -> u32 {
    let n = now();
    if n < NEXT {
        return (NEXT - n) as u32;
    }
    let mut point = Point { x: 0, y: 0 };
    let ok = GetPhysicalCursorPos(&mut point) != 0;
    if ok && CAPTURE_STAGE == 1 {
        FIRST = point;
        CAPTURE_STAGE = 2;
        NEXT = n + 3000;
        return 3000;
    }
    CAPTURE_STAGE = 0;
    let w = point.x.saturating_sub(FIRST.x).saturating_add(1);
    let h = point.y.saturating_sub(FIRST.y).saturating_add(1);
    let mut offset = 0;
    if ok && (1..=IMAGE_SIDE).contains(&w) && (1..=IMAGE_SIDE).contains(&h) {
        let n = read_editor();
        let mut used = 0u8;
        for line in work(n).split(|&c| c == 10) {
            let mut tokens = line
                .split(|&c| matches!(c, 32 | 9 | 13))
                .filter(|item| !item.is_empty());
            if tokens.next().is_some_and(|word| equals(word, b"ref")) {
                if let Some([id @ 48..=55]) = tokens.next() {
                    used |= 1 << (id - 48);
                }
            }
        }
        if let Some(id) = (0..8).find(|i| used & (1 << i) == 0) {
            if n + (w * h * 6) as usize + 32 <= TEXT_LIMIT {
                let output = work(TEXT_LIMIT + 1);
                let result = capture(
                    Area {
                        x: FIRST.x,
                        y: FIRST.y,
                        w,
                        h,
                    },
                    |pixels| {
                        let mut i = 0;
                        for &b in b"\r\nref " {
                            output[i] = b as u16;
                            i += 1;
                        }
                        output[i] = 48 + id as u16;
                        output[i + 1] = 32;
                        i += 2;
                        i += number(w, &mut output[i..]);
                        output[i] = 32;
                        i += 1;
                        i += number(h, &mut output[i..]);
                        output[i] = 32;
                        i += 1;
                        for &rgb in pixels {
                            for shift in [20, 16, 12, 8, 4, 0] {
                                output[i] =
                                    b"0123456789ABCDEF"[((rgb >> shift) & 15) as usize] as u16;
                                i += 1;
                            }
                        }
                        output[i] = 13;
                        output[i + 1] = 10;
                        output[i + 2] = 0;
                        i + 2
                    },
                );
                offset = result.unwrap_or(0);
                if offset > 0 {
                    SendMessageW(EDIT, 0x00b1, n, n as L);
                    SendMessageW(EDIT, 0x00c2, 1, WORK as L);
                }
            }
        }
    }
    ShowWindow(BUILDER, 5);
    SetForegroundWindow(BUILDER);
    log(
        0,
        if offset != 0 {
            b"Reference appended"
        } else {
            b"Capture failed, area too large, or no free reference slot"
        },
    );
    u32::MAX
}
pub(super) unsafe fn builder_stop_key() {
    if CAPTURE_STAGE != 0 {
        CAPTURE_STAGE = 0;
        ShowWindow(BUILDER, 5);
        log(0, b"Capture cancelled");
    }
    stop_builder(b"Stopped");
}

unsafe fn layout() {
    if EDIT == 0 {
        return;
    }
    let mut r: Rect = core::mem::zeroed();
    if GetClientRect(BUILDER, &mut r) == 0 {
        return;
    }
    let dpi = window_dpi(BUILDER);
    let px = |v| scale(v, dpi);
    let w = r.right.max(px(530));
    let h = r.bottom.max(px(340));
    let place = |hwnd, x: i32, y: i32, width: i32, height: i32| {
        SetWindowPos(hwnd, 0, x, y, width, height, 0x14);
    };
    place(INSERT, px(8), px(8), w - px(544) + px(200), px(240));
    let start = w - px(334);
    for (i, &button) in BUTTONS_UI[..6].iter().enumerate() {
        place(button, start + px(i as i32 * 54), px(6), px(52), px(26));
    }
    place(LOAD_LINE, px(8), px(39), px(65), px(25));
    place(PARAMETERS, px(77), px(40), w - px(220), px(24));
    place(APPLY_LINE, w - px(139), px(39), px(70), px(25));
    place(REVERT, w - px(65), px(39), px(57), px(25));
    place(EDIT, px(8), px(69), w - px(16), h - px(177));
    place(LOG, px(8), h - px(103), w - px(16), px(62));
    for (i, &button) in BUTTONS_UI[6..].iter().enumerate() {
        place(button, px(8 + i as i32 * 74), h - px(34), px(72), px(26));
    }
}

pub(super) unsafe fn open_builder() {
    if MODE != 0 || DIALOG || BUILDER != 0 {
        return;
    }
    DIALOG = true;
    WORK = VirtualAlloc(null_mut(), (TEXT_LIMIT + 1) * size_of::<u16>(), 0x3000, 4).cast();
    SAVED = VirtualAlloc(
        null_mut(),
        (TEXT_LIMIT + 1 + PATH_CAP) * size_of::<u16>(),
        0x3000,
        4,
    )
    .cast();
    CODE = VirtualAlloc(null_mut(), size_of::<Program>(), 0x3000, 4).cast();
    if WORK.is_null() || SAVED.is_null() || CODE.is_null() {
        clear_builder();
        status(w!("Builder memory unavailable"));
        return;
    }
    Program::initialize(CODE);
    if !REGISTERED {
        REGISTERED = RegisterClassW(&WndClass {
            style: 0,
            proc: Some(procedure),
            cls_extra: 0,
            wnd_extra: 0,
            inst: INST,
            icon: LoadIconW(INST, 101usize as *const u16),
            cursor: LoadCursorW(0, 32512usize as *const u16),
            bg: PANEL_BRUSH,
            menu: null(),
            class: w!("MacroTaskBuilder"),
        }) != 0;
    }
    if REGISTERED {
        BUILDER = owned_panel_style(
            w!("MacroTaskBuilder"),
            w!("Macro Builder"),
            606,
            444,
            0x80cc0000,
        );
    }
    if BUILDER == 0 {
        clear_builder();
        status(w!("Could not open Builder"));
        return;
    }
    EnableWindow(MAIN, 0);
    INSERT = control_on(
        BUILDER,
        w!("COMBOBOX"),
        w!(""),
        520,
        0,
        0,
        180,
        240,
        0x210003,
    );
    for &(title, _) in TEMPLATES {
        SendMessageW(INSERT, 0x143, 0, title as L);
    }
    SendMessageW(INSERT, 0x14e, 0, 0);
    EDIT = control_on(BUILDER, w!("EDIT"), w!(""), 521, 0, 0, 0, 0, 0x00b110c4);
    LOG = control_on(BUILDER, w!("LISTBOX"), w!(""), 522, 0, 0, 0, 0, 0x00a01000);
    PARAMETERS = control_on(BUILDER, w!("EDIT"), w!(""), 523, 0, 0, 0, 0, 0x00810080);
    SendMessageW(PARAMETERS, 0xc5, 1000, 0);
    // Use standard buttons to retain native focus cues and accessibility.
    LOAD_LINE = control_on(
        BUILDER,
        w!("BUTTON"),
        w!("Edit line"),
        524,
        0,
        0,
        0,
        0,
        0x10000,
    );
    APPLY_LINE = control_on(
        BUILDER,
        w!("BUTTON"),
        w!("Apply line"),
        525,
        0,
        0,
        0,
        0,
        0x10000,
    );
    REVERT = control_on(
        BUILDER,
        w!("BUTTON"),
        w!("Revert"),
        526,
        0,
        0,
        0,
        0,
        0x10000,
    );
    for (i, title) in [
        w!("Add"),
        w!("Delete"),
        w!("Copy"),
        w!("Up"),
        w!("Down"),
        w!("Undo"),
        w!("Open"),
        w!("Save"),
        w!("Capture ref"),
        w!("Run"),
        w!("Pause"),
        w!("Stop"),
        w!("Step"),
    ]
    .into_iter()
    .enumerate()
    {
        BUTTONS_UI[i] = control_on(
            BUILDER,
            w!("BUTTON"),
            title,
            500 + i as i32,
            0,
            0,
            0,
            0,
            0x10000,
        );
    }
    if EDIT == 0
        || LOG == 0
        || [INSERT, PARAMETERS, LOAD_LINE, APPLY_LINE, REVERT].contains(&0)
        || BUTTONS_UI.into_iter().any(|h| h == 0)
    {
        close_builder();
        status(w!("Could not create Builder controls"));
        return;
    }
    SendMessageW(EDIT, 0x00c5, TEXT_LIMIT, 0);
    for (i, &c) in EXAMPLE.iter().enumerate() {
        write(WORK.add(i), c as u16);
    }
    SetWindowTextW(EDIT, WORK);
    mark_saved(EXAMPLE.len());
    log(
        0,
        b"Select a command and Add. Edit its parameters in the workflow.",
    );
    refresh_builder();
    layout();
    ShowWindow(BUILDER, 5);
    SetFocus(EDIT);
}

unsafe fn clear_builder() {
    for p in [WORK.cast::<u8>(), SAVED.cast(), CODE.cast()] {
        if !p.is_null() {
            VirtualFree(p, 0, 0x8000);
        }
    }
    WORK = null_mut();
    SAVED = null_mut();
    CODE = null_mut();
    BUILDER = 0;
    EDIT = 0;
    LOG = 0;
    PARAMETERS = 0;
    EDIT_LINE = -1;
    DIRECTORY_LEN = 0;
    DIALOG = false;
    CAPTURE_STAGE = 0;
}
pub(super) unsafe fn close_builder() {
    if BUILDER != 0 {
        DestroyWindow(BUILDER);
    }
}
pub(super) unsafe fn builder_escape() {
    if RUNNING || CAPTURE_STAGE != 0 {
        builder_stop_key();
    } else if can_replace() {
        close_builder();
    }
}
unsafe extern "system" fn procedure(h: H, msg: u32, param: W, l: L) -> L {
    match msg {
        0x0005 => {
            layout();
            0
        }
        0x02e0 => {
            if l != 0 {
                let r = &*(l as *const Rect);
                SetWindowPos(
                    h,
                    0,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    0x14,
                );
                for child in [EDIT, INSERT, LOG, PARAMETERS, LOAD_LINE, APPLY_LINE, REVERT]
                    .into_iter()
                    .chain(BUTTONS_UI)
                {
                    SendMessageW(child, 0x30, font_for(child, 0) as W, 1);
                }
                layout();
            }
            0
        }
        0x0024 => {
            #[repr(C)]
            struct Limits {
                reserved: Point,
                max_size: Point,
                max_pos: Point,
                min_track: Point,
                max_track: Point,
            }
            let m = &mut *(l as *mut Limits);
            let dpi = window_dpi(h);
            m.min_track = Point {
                x: scale(560, dpi),
                y: scale(390, dpi),
            };
            0
        }
        0x0111 if param & 0xffff == 521 && param >> 16 == 0x300 => {
            EDIT_LINE = -1;
            0
        }
        0x0111 if param >> 16 == 0 && BUILDER == h => {
            let id = param & 0xffff;
            match id {
                509 => begin(false),
                510 if RUNNING && !PAUSED => {
                    PAUSE_WANTED = !PAUSE_WANTED;
                    if PAUSE_WANTED && !(*addr_of_mut!(DESKTOP)).holding() {
                        park();
                    } else {
                        refresh_builder();
                    }
                }
                511 => builder_stop_key(),
                512 => begin(true),
                _ if RUNNING => {}
                500 => insert(),
                501..=504 => line_edit(id),
                505 => {
                    SendMessageW(EDIT, 0x00c7, 0, 0);
                    SetFocus(EDIT);
                }
                506 | 507 => file(id == 507),
                508 => start_capture(),
                524 => edit_parameters(false),
                525 => edit_parameters(true),
                526 => {
                    if can_replace() {
                        SetWindowTextW(EDIT, SAVED);
                        log(0, b"Reverted to last open or save");
                    }
                }
                _ => {}
            }
            0
        }
        0x0010 => {
            builder_stop_key();
            if can_replace() {
                close_builder();
            }
            0
        }
        0x0002 if BUILDER == h => {
            stop_builder(b"Stopped");
            clear_builder();
            EnableWindow(MAIN, 1);
            0
        }
        _ => DefWindowProcW(h, msg, param, l),
    }
}
