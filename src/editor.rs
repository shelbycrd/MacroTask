use super::*;

// Transactional editor: original and one undo snapshot exist only while open.
// No edits touch files; Apply changes memory, Cancel/X restores the original.
pub(super) static mut EDITOR: H = 0;
static mut REGISTERED: bool = false;
static mut LIST: H = 0;
static mut DELAY: H = 0;
static mut NOTE: H = 0;
static mut SUMMARY: H = 0;
static mut PAGE: usize = 0;
const PAGE_SIZE: usize = 64;
#[derive(Clone, Copy)]
struct Snapshot {
    ptr: *mut Event,
    count: usize,
    duration: u32,
    has_duration: bool,
}
const EMPTY: Snapshot = Snapshot {
    ptr: null_mut(),
    count: 0,
    duration: 0,
    has_duration: false,
};
static mut ORIGINAL: Snapshot = EMPTY;
static mut UNDO: Snapshot = EMPTY;
static mut UNDO_VALID: bool = false;
static mut APPLIED: bool = false;

fn duration_of(events: &[Event], has_duration: bool, duration: u32) -> u32 {
    if has_duration {
        duration
    } else {
        events.last().map_or(0, |e| e.t)
    }
}
fn gap(events: &[Event], index: usize) -> u32 {
    events[index].t - if index == 0 { 0 } else { events[index - 1].t }
}
fn change_delay(events: &mut [Event], duration: &mut u32, index: usize, delay: u32) -> bool {
    if index >= events.len() {
        return false;
    }
    let delta = delay as i64 - gap(events, index) as i64;
    let end = *duration as i64 + delta;
    if !(0..=MAX_MS as i64).contains(&end) {
        return false;
    }
    for e in &mut events[index..] {
        e.t = (e.t as i64 + delta) as u32;
    }
    *duration = end as u32;
    true
}

// Identity is based on playback's held-key/button tracking. Repeated downs,
// unmatched pairs, or differing scan/extended metadata are not deleted.
fn transition(e: Event) -> Option<(u32, bool)> {
    match e.kind {
        1 => Some((e.a as u32, e.c & 0x80 == 0)),
        0x201 | 0x202 => Some((256, e.kind == 0x201)),
        0x204 | 0x205 => Some((257, e.kind == 0x204)),
        0x207 | 0x208 => Some((258, e.kind == 0x207)),
        0x20b | 0x20c => Some((259 + (e.c >> 16), e.kind == 0x20b)),
        _ => None,
    }
}
fn deletion(events: &[Event], index: usize) -> Option<(usize, Option<usize>)> {
    let e = *events.get(index)?;
    if let Some((id, down)) = transition(e) {
        let same = |e: &Event| transition(*e).is_some_and(|(v, _)| v == id);
        let (start, end) = if down {
            (
                index,
                index + 1 + events[index + 1..].iter().position(same)?,
            )
        } else {
            (events[..index].iter().rposition(same)?, index)
        };
        if transition(events[start]) != Some((id, true))
            || transition(events[end]) != Some((id, false))
            || events[..start]
                .iter()
                .rfind(|x| same(x))
                .is_some_and(|x| transition(*x) == Some((id, true)))
            || (id < 256
                && (events[start].b != events[end].b || events[start].c & 1 != events[end].c & 1))
            || events.len() <= 2
        {
            return None;
        }
        Some((start, Some(end)))
    } else if matches!(e.kind, RELATIVE_MOVE | 0x200 | 0x20a | 0x20e) && events.len() > 1 {
        Some((index, None))
    } else {
        None
    } // absolute anchors are protected
}
// A held input makes the tail part of a gesture, not silence.
fn held_at_end(events: &[Event]) -> bool {
    let mut held = [false; 262];
    for &e in events {
        if let Some((id, down)) = transition(e) {
            held[id as usize] = down;
        }
    }
    held.into_iter().any(|down| down)
}
fn trim(events: &mut [Event], duration: &mut u32, leading: bool) {
    if leading {
        let offset = events[0].t;
        for e in events {
            e.t -= offset;
        }
        *duration -= offset;
    } else {
        // The recorder stamps a final pointer correction at Stop. Retain
        // its position but move it to the last action, preserving order.
        let end = events
            .iter()
            .rposition(|e| e.kind != POSITION_ANCHOR)
            .unwrap_or(0);
        *duration = events[end].t;
        for e in &mut events[end + 1..] {
            e.t = *duration;
        }
    }
}
fn parse_ms(text: &[u16]) -> Option<u32> {
    if text.is_empty() {
        return None;
    }
    let mut n = 0u32;
    for &c in text {
        if !(48..=57).contains(&c) {
            return None;
        }
        n = n.checked_mul(10)?.checked_add((c - 48) as u32)?;
        if n > MAX_MS {
            return None;
        }
    }
    Some(n)
}
unsafe fn events() -> &'static mut [Event] {
    core::slice::from_raw_parts_mut(EVENTS, COUNT)
}
unsafe fn store_snapshot(ptr: *mut Event) -> Snapshot {
    core::ptr::copy_nonoverlapping(EVENTS, ptr, COUNT);
    Snapshot {
        ptr,
        count: COUNT,
        duration: DURATION,
        has_duration: HAS_DURATION,
    }
}
unsafe fn restore(s: Snapshot) {
    core::ptr::copy_nonoverlapping(s.ptr, EVENTS, s.count);
    COUNT = s.count;
    DURATION = s.duration;
    HAS_DURATION = s.has_duration;
}
// Viewing costs no recording-sized allocation. The first edit shares
// its rollback copy with Undo. Later edits reuse one additional buffer.
unsafe fn remember() -> bool {
    if ORIGINAL.ptr.is_null() {
        let ptr = VirtualAlloc(null_mut(), COUNT * size_of::<Event>(), 0x3000, 4).cast::<Event>();
        if ptr.is_null() {
            note(w!("Not enough memory to edit."));
            return false;
        }
        ORIGINAL = store_snapshot(ptr);
        UNDO = ORIGINAL;
    } else {
        let mut ptr = UNDO.ptr;
        if ptr == ORIGINAL.ptr {
            ptr = VirtualAlloc(null_mut(), ORIGINAL.count * size_of::<Event>(), 0x3000, 4)
                .cast::<Event>();
            if ptr.is_null() {
                note(w!("Not enough memory to edit."));
                return false;
            }
        }
        UNDO = store_snapshot(ptr);
    }
    UNDO_VALID = true;
    true
}
unsafe fn total() -> u32 {
    duration_of(events(), HAS_DURATION, DURATION)
}

struct Text {
    buf: [u16; 128],
    len: usize,
}
impl Text {
    fn new() -> Self {
        Self {
            buf: [0; 128],
            len: 0,
        }
    }
    fn add(mut self, s: &[u8]) -> Self {
        for &b in s {
            self.buf[self.len] = b as u16;
            self.len += 1;
        }
        self
    }
    fn num(self, n: u32) -> Self {
        let this = if n >= 10 { self.num(n / 10) } else { self };
        this.add(&[48 + (n % 10) as u8])
    }
    fn signed(self, n: i32) -> Self {
        if n < 0 {
            self.add(b"-").num(n.unsigned_abs())
        } else {
            self.num(n as u32)
        }
    }
    fn row(e: Event, i: usize, delta: u32) -> Self {
        let mut s = Self::new()
            .num((i + 1) as u32)
            .add(b"   ")
            .num(e.t)
            .add(b" ms   +")
            .num(delta)
            .add(b"   ");
        s = match e.kind {
            1 => s
                .add(if e.c & 0x80 == 0 {
                    b"Key down VK "
                } else {
                    b"Key up VK "
                })
                .num(e.a as u32),
            RELATIVE_MOVE => s.add(b"Move d").signed(e.a).add(b",").signed(e.b),
            POSITION_ANCHOR => s.add(b"Anchor ").signed(e.a).add(b",").signed(e.b),
            0x200 => s.add(b"Move ").signed(e.a).add(b",").signed(e.b),
            0x201 | 0x202 => s.add(if e.kind == 0x201 {
                b"Left down"
            } else {
                b"Left up"
            }),
            0x204 | 0x205 => s.add(if e.kind == 0x204 {
                b"Right down"
            } else {
                b"Right up"
            }),
            0x207 | 0x208 => s.add(if e.kind == 0x207 {
                b"Middle down"
            } else {
                b"Middle up"
            }),
            0x20b | 0x20c => s
                .add(if e.kind == 0x20b {
                    b"X down "
                } else {
                    b"X up "
                })
                .num(e.c >> 16),
            _ => s
                .add(if e.kind == 0x20e {
                    b"H-scroll "
                } else {
                    b"Scroll "
                })
                .signed((e.c >> 16) as i16 as i32),
        };
        s
    }
}
unsafe fn note(text: *const u16) {
    SetWindowTextW(NOTE, text);
}
unsafe fn selected() -> Option<usize> {
    let row = SendMessageW(LIST, 0x188, 0, 0);
    if row < 0 {
        None
    } else {
        let i = PAGE * PAGE_SIZE + row as usize;
        if i < COUNT {
            Some(i)
        } else {
            None
        }
    }
}
unsafe fn selection() {
    if let Some(i) = selected() {
        SetWindowTextW(DELAY, Text::new().num(gap(events(), i)).buf.as_ptr());
    } else {
        SetWindowTextW(DELAY, w!(""));
    }
}
unsafe fn redraw(index: usize) {
    let i = index.min(COUNT - 1);
    PAGE = i / PAGE_SIZE;
    SendMessageW(LIST, 0xb, 0, 0); // WM_SETREDRAW
    SendMessageW(LIST, 0x184, 0, 0); // LB_RESETCONTENT
    for j in PAGE * PAGE_SIZE..((PAGE + 1) * PAGE_SIZE).min(COUNT) {
        let row = Text::row(event(j), j, gap(events(), j));
        if SendMessageW(LIST, 0x180, 0, row.buf.as_ptr() as L) < 0 {
            SendMessageW(LIST, 0x184, 0, 0);
            SendMessageW(LIST, 0xb, 1, 0);
            note(w!("Cannot display events. Cancel and reopen."));
            return;
        }
    }
    SendMessageW(LIST, 0x186, i % PAGE_SIZE, 0);
    SendMessageW(LIST, 0xb, 1, 0);
    InvalidateRect(LIST, null(), 1);
    selection();
    let summary = Text::new()
        .num(COUNT as u32)
        .add(b" events | ")
        .num(total())
        .add(b" ms | Page ")
        .num((PAGE + 1) as u32)
        .add(b"/")
        .num(((COUNT + PAGE_SIZE - 1) / PAGE_SIZE) as u32);
    SetWindowTextW(SUMMARY, summary.buf.as_ptr());
}
unsafe fn edit(id: u32) {
    if matches!(id, 405 | 406) && selected().is_none() {
        note(w!("Select an event first."));
        return;
    }
    let i = selected().unwrap_or(PAGE * PAGE_SIZE).min(COUNT - 1);
    let mut next = i;
    match id {
        413 => next = 0,
        414 => next = COUNT - 1,
        402 | 403 => {
            if id == 402 && PAGE > 0 {
                next = (PAGE - 1) * PAGE_SIZE;
            }
            if id == 403 && (PAGE + 1) * PAGE_SIZE < COUNT {
                next = (PAGE + 1) * PAGE_SIZE;
            }
        }
        405 => {
            let mut buf = [0u16; 16];
            let n = GetWindowTextW(DELAY, buf.as_mut_ptr(), 16) as usize;
            let Some(delay) = parse_ms(&buf[..n]) else {
                note(w!("Enter a delay from 0 to 86400000 ms."));
                return;
            };
            let mut duration = total();
            if delay == gap(events(), i) {
                return;
            }
            let end = duration as i64 + delay as i64 - gap(events(), i) as i64;
            if !(0..=MAX_MS as i64).contains(&end) {
                note(w!("Result exceeds 24 hours."));
                return;
            }
            if !remember() {
                return;
            }
            if change_delay(events(), &mut duration, i, delay) {
                DURATION = duration;
                HAS_DURATION = true;
            }
            note(w!("Delay changed; later events shifted."));
        }
        406 => {
            let Some((first, second)) = deletion(events(), i) else {
                note(w!("Protected anchor, ambiguous pair, or last action."));
                return;
            };
            if !remember() {
                return;
            }
            DURATION = total();
            HAS_DURATION = true;
            // Remove the later match first, preserving timestamps of survivors.
            for at in [second, Some(first)].into_iter().flatten() {
                core::ptr::copy(EVENTS.add(at + 1), EVENTS.add(at), COUNT - at - 1);
                COUNT -= 1;
            }
            next = first.min(COUNT - 1);
            note(w!("Deleted safely; remaining timestamps unchanged."));
        }
        407 | 408 => {
            if id == 408 && held_at_end(events()) {
                note(w!("Input held until Stop. Tail preserved."));
                return;
            }
            let mut duration = total();
            if !remember() {
                return;
            }
            trim(events(), &mut duration, id == 407);
            DURATION = duration;
            HAS_DURATION = true;
            note(w!("Idle pause trimmed; event order preserved."));
        }
        409 => {
            if !UNDO_VALID {
                note(w!("Nothing to undo."));
                return;
            }
            restore(UNDO);
            UNDO_VALID = false;
            note(w!("Last edit undone."));
        }
        410 => {
            if ORIGINAL.ptr.is_null() {
                return;
            }
            if !remember() {
                return;
            }
            restore(ORIGINAL);
            next = 0;
            note(w!("Original recording restored."));
        }
        411 => {
            APPLIED = true;
            close_editor();
            status(w!("Macro edited - save in Settings"));
            return;
        }
        412 => {
            close_editor();
            return;
        }
        _ => return,
    }
    redraw(next);
}
pub(super) unsafe fn open_editor() {
    if MODE != 0 || DIALOG || COUNT == 0 || EDITOR != 0 {
        return;
    }
    // Block the early Record hook before window creation can pump messages.
    DIALOG = true;
    APPLIED = false;
    if !REGISTERED {
        let c = WndClass {
            style: 0,
            proc: Some(editor_wnd),
            cls_extra: 0,
            wnd_extra: 0,
            inst: INST,
            icon: LoadIconW(INST, 101usize as *const u16),
            cursor: LoadCursorW(0, 32512usize as *const u16),
            bg: PANEL_BRUSH,
            menu: null(),
            class: w!("MacroTaskEditor"),
        };
        REGISTERED = RegisterClassW(&c) != 0;
    }
    if REGISTERED {
        EDITOR = owned_panel(w!("MacroTaskEditor"), w!("Macro editor"), 468, 396);
    }
    if EDITOR == 0 {
        DIALOG = false;
        status(w!("Could not open editor"));
        return;
    }
    unregister_shortcuts();
    EnableWindow(MAIN, 0);
    let label = |s, x, y, width| control_on(EDITOR, w!("STATIC"), s, 0, x, y, width, 24, 0x200);
    let button =
        |s, id, x, y, width| control_on(EDITOR, w!("BUTTON"), s, id, x, y, width, 30, 0x1000b);
    SUMMARY = label(w!(""), 12, 10, 444);
    LIST = control_on(
        EDITOR,
        w!("LISTBOX"),
        w!(""),
        401,
        12,
        39,
        444,
        176,
        0xa10001 | 0x100,
    );
    let first = button(w!("|<"), 413, 12, 222, 36);
    let prev = button(w!("Prev"), 402, 52, 222, 54);
    let next = button(w!("Next"), 403, 110, 222, 54);
    let last = button(w!(">|"), 414, 168, 222, 36);
    label(w!("Delay before (ms)"), 212, 225, 158);
    DELAY = control_on(
        EDITOR,
        w!("EDIT"),
        w!(""),
        404,
        374,
        222,
        82,
        30,
        0x810080 | 0x2000,
    );
    SendMessageW(DELAY, 0xc5, 8, 0); // EM_SETLIMITTEXT
    let set = button(w!("Set delay"), 405, 12, 260, 105);
    let del = button(w!("Delete"), 406, 125, 260, 105);
    let trim_start = button(w!("Trim start"), 407, 238, 260, 105);
    let trim_end = button(w!("Trim end"), 408, 351, 260, 105);
    let undo_btn = button(w!("Undo"), 409, 12, 298, 105);
    let revert = button(w!("Revert"), 410, 125, 298, 105);
    let apply = button(w!("Apply"), 411, 238, 298, 105);
    let cancel = button(w!("Cancel"), 412, 351, 298, 105);
    NOTE = control_on(
        EDITOR,
        w!("STATIC"),
        w!("Edit a delay or delete a matched pair. Apply to keep edits."),
        0,
        12,
        337,
        444,
        47,
        0,
    );
    if [
        SUMMARY, LIST, DELAY, NOTE, first, last, prev, next, set, del, trim_start, trim_end,
        undo_btn, revert, apply, cancel,
    ]
    .contains(&0)
    {
        close_editor();
        status(w!("Could not create editor controls"));
        return;
    }
    redraw(0);
    ShowWindow(EDITOR, 5);
    SetFocus(LIST);
}
unsafe fn free_snapshots() {
    if UNDO.ptr != ORIGINAL.ptr && !UNDO.ptr.is_null() {
        VirtualFree(UNDO.ptr.cast(), 0, 0x8000);
    }
    if !ORIGINAL.ptr.is_null() {
        VirtualFree(ORIGINAL.ptr.cast(), 0, 0x8000);
    }
    ORIGINAL = EMPTY;
    UNDO = EMPTY;
    UNDO_VALID = false;
}
pub(super) unsafe fn close_editor() {
    if EDITOR != 0 {
        DestroyWindow(EDITOR);
    }
}
unsafe extern "system" fn editor_wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
        0x2e0 => {
            dpi_changed(h, wparam, l);
            0
        }
        0x2b if l != 0 => {
            draw_button(&*(l as *const DrawItem));
            1
        }
        0x138 | 0x134 => control_colors(wparam as H, l, false),
        0x133 => control_colors(wparam as H, l, true),
        0x111 => {
            let id = (wparam & 0xffff) as u32;
            if id == 401 && wparam >> 16 == 1 {
                selection();
            } else if wparam >> 16 == 0 && (402..=414).contains(&id) {
                edit(id);
            }
            0
        }
        0x10 => {
            close_editor();
            0
        }
        2 => {
            if EDITOR == h {
                if !APPLIED && !ORIGINAL.ptr.is_null() {
                    restore(ORIGINAL);
                }
                free_snapshots();
                EDITOR = 0;
                DIALOG = false;
                EnableWindow(MAIN, 1);
                if !TRAY_HIDDEN {
                    register_shortcuts(BINDINGS);
                    SetForegroundWindow(MAIN);
                    refresh();
                    ready();
                }
            }
            0
        }
        _ => DefWindowProcW(h, m, wparam, l),
    }
}

#[cfg(test)]
#[test]
fn editor_timeline_and_pair_rules() {
    let e = |t, kind, a, b, c| Event { t, kind, a, b, c };
    let mut seq = [
        e(30, 1, 65, 30, 0),
        e(50, RELATIVE_MOVE, 1, 2, 0),
        e(90, 1, 65, 30, 0x80),
        e(110, POSITION_ANCHOR, 10, 20, 0),
    ];
    let mut duration = 160;
    assert_eq!(deletion(&seq, 0), Some((0, Some(2))));
    assert_eq!(deletion(&seq, 2), Some((0, Some(2))));
    assert_eq!(deletion(&seq, 1), Some((1, None)));
    assert_eq!(deletion(&seq, 3), None);
    assert!(change_delay(&mut seq, &mut duration, 1, 0));
    assert_eq!(seq.map(|x| x.t), [30, 30, 70, 90]);
    assert_eq!(duration, 140);
    assert!(!change_delay(&mut seq, &mut duration, 0, MAX_MS));
    trim(&mut seq, &mut duration, true);
    assert_eq!(seq.map(|x| x.t), [0, 0, 40, 60]);
    assert_eq!(duration, 110);
    trim(&mut seq, &mut duration, false);
    assert_eq!(duration, 40);
    assert_eq!(seq[3].t, 40);
    let repeated = [
        e(0, 1, 65, 30, 0),
        e(1, 1, 65, 30, 0),
        e(2, 1, 65, 30, 0x80),
        e(3, 0x200, 0, 0, 0),
    ];
    for i in 0..3 {
        assert_eq!(deletion(&repeated, i), None);
    }
    let unmatched = [e(0, 0x201, 1, 1, 0), e(2, RELATIVE_MOVE, 2, 2, 0)];
    assert_eq!(deletion(&unmatched, 0), None);
    assert!(held_at_end(&unmatched));
    let drag = [
        e(1, 0x20b, 0, 0, 65536),
        e(2, RELATIVE_MOVE, 2, 2, 0),
        e(3, 0x20c, 0, 0, 65536),
    ];
    assert_eq!(deletion(&drag, 2), Some((0, Some(2))));
    assert!(!held_at_end(&drag));
    assert_eq!(deletion(&[drag[0], drag[2]], 0), None);
    let mut mismatch = drag;
    mismatch[2].c = 131072;
    assert_eq!(deletion(&mismatch, 0), None);
    assert!(held_at_end(&mismatch));
    assert_eq!(parse_ms(&[56, 54, 52, 48, 48, 48, 48, 49]), None);
    assert_eq!(parse_ms(&[49, 50, 51]), Some(123));
    assert_eq!(parse_ms(&[45, 49]), None);
    assert_eq!(parse_ms(&[]), None);
}

// Called from the serialized state regression only.
#[cfg(test)]
pub(super) unsafe fn snapshot_regression() {
    let saved = (EVENTS, COUNT, DURATION, HAS_DURATION);
    let mut data = [Event {
        t: 10,
        kind: 0x200,
        a: 1,
        b: 2,
        c: 0,
    }; 3];
    EVENTS = data.as_mut_ptr();
    COUNT = 3;
    DURATION = 10;
    HAS_DURATION = false;
    assert!(remember() && UNDO.ptr == ORIGINAL.ptr);
    COUNT = 2;
    DURATION = 15;
    HAS_DURATION = true;
    assert!(remember() && UNDO.ptr != ORIGINAL.ptr);
    COUNT = 1;
    DURATION = 20;
    restore(UNDO);
    assert!(COUNT == 2 && DURATION == 15 && HAS_DURATION);
    restore(ORIGINAL);
    assert!(COUNT == 3 && DURATION == 10 && !HAS_DURATION);
    assert!(remember());
    free_snapshots();
    assert!(ORIGINAL.ptr.is_null() && UNDO.ptr.is_null() && !UNDO_VALID);
    (EVENTS, COUNT, DURATION, HAS_DURATION) = saved;
}

#[test]
fn maximum_timeline() {
    let mut seq = vec![
        Event {
            kind: RELATIVE_MOVE,
            a: i32::MIN,
            b: i32::MAX,
            c: 0,
            t: 1
        };
        MAX
    ];
    let mut end = 1;
    assert!(change_delay(&mut seq, &mut end, 0, MAX_MS));
    assert_eq!(seq[MAX - 1].t, MAX_MS);
    assert!(!change_delay(&mut seq, &mut end, MAX - 1, 1));
    assert_eq!(end, MAX_MS);
    let row = Text::row(seq[MAX - 1], MAX - 1, MAX_MS);
    assert!(row.len < row.buf.len() && row.buf[row.len] == 0);
    trim(&mut seq, &mut end, true);
    assert!(seq.iter().all(|e| e.t == 0) && end == 0);
}
