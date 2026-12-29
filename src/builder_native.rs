//! Window, screen and input operations for the workflow interpreter.
use super::*;
use crate::workflow::*;

#[link(name = "user32")]
extern "system" {
    pub(super) fn GetClientRect(h: H, rect: *mut Rect) -> i32;
    fn ClientToScreen(h: H, point: *mut Point) -> i32;
    fn EnumWindows(callback: unsafe extern "system" fn(H, L) -> i32, user: L) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    fn GetDC(h: H) -> H;
    fn ReleaseDC(h: H, dc: H) -> i32;
    fn MonitorFromPoint(p: Point, flags: u32) -> H;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcessId() -> u32;
    fn GetFileType(h: H) -> u32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: H) -> H;
    fn DeleteDC(dc: H) -> i32;
    fn CreateDIBSection(
        dc: H,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut u32,
        section: H,
        offset: u32,
    ) -> H;
    fn BitBlt(dest: H, x: i32, y: i32, w: i32, h: i32, src: H, sx: i32, sy: i32, rop: u32) -> i32;
    fn GdiFlush() -> i32;
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bpp: u16,
    rest: [u32; 6],
}

pub(super) unsafe fn capture<T>(area: Area, process: impl FnOnce(&[u32]) -> T) -> Option<T> {
    if !(1..=SEARCH_SIDE).contains(&area.w) || !(1..=SEARCH_SIDE).contains(&area.h) {
        return None;
    }
    for x in [area.x, area.x.checked_add(area.w - 1)?] {
        for y in [area.y, area.y.checked_add(area.h - 1)?] {
            if MonitorFromPoint(Point { x, y }, 0) == 0 {
                return None;
            }
        }
    }
    let screen = GetDC(0);
    if screen == 0 {
        return None;
    }
    let dest = CreateCompatibleDC(screen);
    let header = BitmapInfo {
        size: 40,
        w: area.w,
        h: -area.h,
        planes: 1,
        bpp: 32,
        rest: [0; 6],
    };
    let mut bits = null_mut();
    let bmp = if dest != 0 {
        CreateDIBSection(screen, &header, 0, &mut bits, 0, 0)
    } else {
        0
    };
    let mut result = None;
    if bmp != 0 {
        let old = SelectObject(dest, bmp);
        if old != 0 && old != -1 {
            if !bits.is_null()
                && BitBlt(
                    dest, 0, 0, area.w, area.h, screen, area.x, area.y, 0x40cc0020,
                ) != 0
                && GdiFlush() != 0
            {
                result = Some(process(core::slice::from_raw_parts(
                    bits,
                    (area.w * area.h) as usize,
                )));
            }
            SelectObject(dest, old);
        }
        DeleteObject(bmp);
    }
    if dest != 0 {
        DeleteDC(dest);
    }
    ReleaseDC(0, screen);
    result
}

#[derive(Clone, Copy)]
pub(super) struct Target {
    h: H,
    pid: u32,
    thread: u32,
}
impl Target {
    const NONE: Self = Self {
        h: 0,
        pid: 0,
        thread: 0,
    };
    unsafe fn identity(self) -> bool {
        let mut pid = 0;
        self.h != 0 && GetWindowThreadProcessId(self.h, &mut pid) == self.thread && pid == self.pid
    }
    unsafe fn active(self) -> bool {
        self.identity() && GetForegroundWindow() == self.h && IsWindowVisible(self.h) != 0
    }
    unsafe fn point(self, x: i32, y: i32) -> Option<Point> {
        let mut p = Point { x, y };
        (self.active() && ClientToScreen(self.h, &mut p) != 0 && self.at(p)).then_some(p)
    }
    unsafe fn at(self, p: Point) -> bool {
        if !self.active() || GetAncestor(WindowFromPhysicalPoint(p), 2) != self.h {
            return false;
        }
        let mut r: Rect = core::mem::zeroed();
        let mut origin = Point { x: 0, y: 0 };
        GetClientRect(self.h, &mut r) != 0
            && ClientToScreen(self.h, &mut origin) != 0
            && (origin.x..origin.x.saturating_add(r.right)).contains(&p.x)
            && (origin.y..origin.y.saturating_add(r.bottom)).contains(&p.y)
    }
}
struct Lookup<'a> {
    title: &'a [u16],
    found: Target,
    duplicate: bool,
}
unsafe extern "system" fn find_window(h: H, l: L) -> i32 {
    let context = &mut *(l as *mut Lookup<'_>);
    let mut title = [0u16; 257];
    let n = GetWindowTextW(h, title.as_mut_ptr(), title.len() as i32);
    if n <= 0 || IsWindowVisible(h) == 0 || title[..n as usize] != *context.title {
        return 1;
    }
    let mut pid = 0;
    let thread = GetWindowThreadProcessId(h, &mut pid);
    if pid == GetCurrentProcessId() || pid == 0 || thread == 0 {
        return 1;
    }
    if context.found.h != 0 {
        context.duplicate = true;
        return 0;
    }
    context.found = Target { h, pid, thread };
    1
}

pub(super) struct Desktop {
    target: Target,
    record: Option<LoadedMacro>,
    index: usize,
    typed: usize,
}
impl Desktop {
    pub const fn new() -> Self {
        Self {
            target: Target::NONE,
            record: None,
            index: 0,
            typed: 0,
        }
    }
    pub unsafe fn cleanup(&mut self) -> bool {
        if let Some(record) = self.record.take() {
            VirtualFree(record.events.cast(), 0, 0x8000);
        }
        *self = Self::new();
        release_inputs()
    }
    pub unsafe fn resume(&self) -> bool {
        self.target.h == 0
            || (self.target.identity()
                && (self.target.active()
                    || (SetForegroundWindow(self.target.h) != 0 && self.target.active())))
    }
    unsafe fn select(&mut self, title: &[u16]) -> bool {
        if title.len() > 255 {
            return false;
        }
        let mut context = Lookup {
            title,
            found: Target::NONE,
            duplicate: false,
        };
        let ok = EnumWindows(find_window, addr_of_mut!(context) as L) != 0;
        if !ok || context.duplicate || context.found.h == 0 {
            return false;
        }
        self.target = context.found;
        self.resume()
    }
    unsafe fn move_to(&self, x: i32, y: i32) -> bool {
        let Some(point) = self.target.point(x, y) else {
            return false;
        };
        position_exact(point.x, point.y) && self.target.at(point)
    }
    unsafe fn click(&self, button: u8) -> bool {
        let (down, up, held) = match button {
            1 => (2, 4, 1),
            2 => (8, 16, 2),
            _ => (32, 64, 4),
        };
        let vk = match button {
            1 => 1,
            2 => 2,
            _ => 4,
        };
        if !self.target.active() || GetAsyncKeyState(vk) < 0 || !send_mouse(down, 0) {
            return false;
        }
        BUTTONS |= held;
        if !send_mouse(up, 0) {
            return false;
        }
        BUTTONS &= !held;
        true
    }
    unsafe fn key(&self, key: u8) -> bool {
        if !self.target.active()
            || GetAsyncKeyState(key as i32) < 0
            || would_trigger_shortcut(key as u32)
            || BINDINGS.into_iter().any(|binding| binding as u8 == key)
            || matches!(key,0x10..=0x12|0x5b|0x5c|0xa0..=0xa5)
        {
            return false;
        }
        if !send_key(key as u16, 0, 0) {
            return false;
        }
        write(
            addr_of_mut!(KEYS).cast::<u32>().add(key as usize),
            0x8000_0000,
        );
        if !send_key(key as u16, 0, 2) {
            return false;
        }
        write(addr_of_mut!(KEYS).cast::<u32>().add(key as usize), 0);
        true
    }
    unsafe fn type_unit(&self, unit: u16) -> bool {
        if !self.target.active() {
            return false;
        }
        let input = |flags| Input {
            kind: 1,
            data: InputData {
                key: KeyInput {
                    vk: 0,
                    scan: unit,
                    flags,
                    time: 0,
                    extra: 0,
                },
            },
        };
        let pair = [input(4), input(6)];
        match SendInput(2, pair.as_ptr(), size_of::<Input>() as i32) {
            2 => true,
            1 => {
                if SendInput(1, &pair[1], size_of::<Input>() as i32) != 1 {
                    SendInput(1, &pair[1], size_of::<Input>() as i32);
                }
                false
            }
            _ => false,
        }
    }
    unsafe fn recorded(&mut self, path: &[u16], directory: &[u16], elapsed: u32) -> Action {
        if !self.target.active() {
            return Action::Fail(TARGET_ERROR);
        }
        if self.record.is_none() {
            let mut name = [0u16; 1024];
            if !recording_path(path, directory, &mut name) {
                return Action::Fail(b"Choose a local .loop path or save beside the recording");
            }
            let h = CreateFileW(name.as_ptr(), 0x80000000, 1, null_mut(), 3, 0x80, 0);
            if h == -1 {
                return Action::Fail(b"Cannot open recording");
            }
            if GetFileType(h) != 1 {
                CloseHandle(h);
                return Action::Fail(b"Recording must be a disk file");
            }
            let Ok(record) = read_recording(h) else {
                return Action::Fail(b"Invalid recording");
            };
            let events = core::slice::from_raw_parts(record.events, record.count);
            if events.iter().any(|e| {
                e.kind == RELATIVE_MOVE
                    || (e.kind == 1 && BINDINGS.into_iter().any(|k| k as i32 & 255 == e.a))
            }) {
                VirtualFree(record.events.cast(), 0, 0x8000);
                return Action::Fail(b"Recording uses relative motion or a reserved shortcut key");
            }
            self.record = Some(record);
            self.index = 0;
        }
        let record = self.record.as_ref().unwrap();
        if self.index == record.count {
            if elapsed < record.duration {
                return Action::Pending(self.wait_with_held_input(record.duration - elapsed));
            }
            let old = self.record.take().unwrap();
            VirtualFree(old.events.cast(), 0, 0x8000);
            return if release_inputs() {
                Action::Done
            } else {
                Action::Fail(b"Could not release recorded input")
            };
        }
        let e = read(record.events.add(self.index));
        if elapsed < e.t {
            return Action::Pending(self.wait_with_held_input(e.t - elapsed));
        }
        // Absolute events use recorded desktop coordinates. Relative motion
        // cannot be constrained safely in advance with pointer acceleration.
        if !self.target.active()
            || (e.kind == 1 && BINDINGS.into_iter().any(|k| k as i32 & 255 == e.a))
            || e.kind == RELATIVE_MOVE
            || (e.kind != 1 && !self.target.at(Point { x: e.a, y: e.b }))
            || !dispatch_event(e)
        {
            return Action::Fail(b"Recording left the target or used unsafe input");
        }
        self.index += 1;
        Action::Pending(0)
    }
    unsafe fn wait_with_held_input(&self, ms: u32) -> u32 {
        if self.holding() {
            ms.min(50)
        } else {
            ms
        }
    }
    pub unsafe fn holding(&self) -> bool {
        BUTTONS != 0 || (0..256).any(|i| KEYS[i] != 0)
    }
}

pub(super) struct Adapter<'a> {
    pub desktop: &'a mut Desktop,
    pub source: &'a [u16],
    pub refs: &'a [Option<Reference>; 8],
    pub directory: &'a [u16],
}
const TARGET_ERROR: &[u8] = b"Target lost, point covered, or input blocked";
impl Adapter<'_> {
    unsafe fn image(&self, search: Search) -> Result<Match, &'static [u8]> {
        let r = self.refs[search.id as usize].ok_or(&b"Missing image reference"[..])?;
        let a = search.area;
        let p = self.desktop.target.point(a.x, a.y).ok_or(TARGET_ERROR)?;
        self.desktop
            .target
            .point(a.x + a.w - 1, a.y)
            .ok_or(TARGET_ERROR)?;
        self.desktop
            .target
            .point(a.x, a.y + a.h - 1)
            .ok_or(TARGET_ERROR)?;
        self.desktop
            .target
            .point(a.x + a.w - 1, a.y + a.h - 1)
            .ok_or(TARGET_ERROR)?;
        let mut template = [0u32; (IMAGE_SIDE * IMAGE_SIDE) as usize];
        let n = (r.w * r.h) as usize;
        for (slot, bytes) in template
            .iter_mut()
            .zip(r.rgb.units(self.source).chunks_exact(6))
        {
            *slot = rgb(bytes).unwrap_or(0);
        }
        capture(
            Area {
                x: p.x,
                y: p.y,
                ..a
            },
            |pixels| {
                locate(
                    pixels,
                    Area { ..a },
                    &template[..n],
                    r.w,
                    r.h,
                    search.tolerance,
                )
            },
        )
        .ok_or(&b"Screen capture failed"[..])
    }
}
impl Host for Adapter<'_> {
    fn action(&mut self, op: Op, elapsed: u32) -> Action {
        unsafe {
            let success = match op {
                Op::Target(s) => {
                    if !self.desktop.select(s.units(self.source)) {
                        return Action::Fail(
                            b"Target title missing, ambiguous, or could not focus",
                        );
                    }
                    true
                }
                Op::Move(x, y) => self.desktop.move_to(x, y),
                Op::Click(x, y, b) => self.desktop.move_to(x, y) && self.desktop.click(b),
                Op::Wheel(x, y, n) => {
                    self.desktop.move_to(x, y) && send_mouse(0x800, (n * 120) as u32)
                }
                Op::Key(k) => self.desktop.key(k),
                Op::Type(s) => {
                    let text = s.units(self.source);
                    if self.desktop.typed == text.len() {
                        self.desktop.typed = 0;
                        true
                    } else if self.desktop.type_unit(text[self.desktop.typed]) {
                        self.desktop.typed += 1;
                        return Action::Pending(0);
                    } else {
                        false
                    }
                }
                Op::Macro(s) => {
                    return self
                        .desktop
                        .recorded(s.units(self.source), self.directory, elapsed)
                }
                Op::Image(search, timeout, click) => match self.image(search) {
                    Ok(Match::Unique(x, y)) => {
                        !click || (self.desktop.move_to(x, y) && self.desktop.click(1))
                    }
                    Ok(_) if elapsed < timeout => {
                        return Action::Pending((timeout - elapsed).min(120))
                    }
                    Ok(Match::Ambiguous) => return Action::Fail(b"Image match ambiguous"),
                    Ok(Match::Missing) => return Action::Fail(b"Image not found before timeout"),
                    Err(error) => return Action::Fail(error),
                },
                _ => false,
            };
            if success {
                Action::Done
            } else {
                Action::Fail(TARGET_ERROR)
            }
        }
    }
    fn condition(&mut self, c: Condition) -> Result<bool, &'static [u8]> {
        unsafe {
            match c {
                Condition::Pixel(x, y, color, tolerance) => {
                    let p = self.desktop.target.point(x, y).ok_or(TARGET_ERROR)?;
                    capture(
                        Area {
                            x: p.x,
                            y: p.y,
                            w: 1,
                            h: 1,
                        },
                        |pixels| distance(color, pixels[0]) <= 3 * tolerance as u32,
                    )
                    .ok_or(&b"Screen capture failed"[..])
                }
                Condition::Image(s) => Ok(matches!(self.image(s)?, Match::Unique(..))),
                _ => Err(&b"Invalid condition"[..]),
            }
        }
    }
}
