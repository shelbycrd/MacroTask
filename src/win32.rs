pub(super) type H = isize;
pub(super) type W = usize;
pub(super) type L = isize;
type Hook = unsafe extern "system" fn(i32, W, L) -> L;
type Proc = unsafe extern "system" fn(H, u32, W, L) -> L;
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Point {
    pub(super) x: i32,
    pub(super) y: i32,
}
#[repr(C)]
pub(super) struct Rect {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}
#[repr(C)]
pub(super) struct Size {
    pub cx: i32,
    pub cy: i32,
}
#[repr(C)]
pub(super) struct MonitorInfo {
    pub size: u32,
    pub monitor: Rect,
    pub work: Rect,
    pub flags: u32,
}
#[repr(C)]
pub(super) struct Msg {
    pub(super) hwnd: H,
    pub(super) message: u32,
    pub(super) w: W,
    pub(super) l: L,
    pub(super) time: u32,
    pub(super) pt: Point,
    pub(super) private: u32,
}
#[repr(C)]
pub(super) struct WndClass {
    pub(super) style: u32,
    pub(super) proc: Option<Proc>,
    pub(super) cls_extra: i32,
    pub(super) wnd_extra: i32,
    pub(super) inst: H,
    pub(super) icon: H,
    pub(super) cursor: H,
    pub(super) bg: H,
    pub(super) menu: *const u16,
    pub(super) class: *const u16,
}
#[repr(C)]
pub(super) struct KeyboardHook {
    pub(super) vk: u32,
    pub(super) scan: u32,
    pub(super) flags: u32,
    pub(super) time: u32,
    pub(super) extra: usize,
}
#[repr(C)]
pub(super) struct MouseHook {
    pub(super) pt: Point,
    pub(super) data: u32,
    pub(super) flags: u32,
    pub(super) time: u32,
    pub(super) extra: usize,
}
// RAWINPUTHEADER + RAWMOUSE, x64 Win32 ABI. The mouse button union is
// represented by its two USHORT members, with the required alignment pad.
#[repr(C)]
pub(super) struct RawDevice {
    pub usage_page: u16,
    pub usage: u16,
    pub flags: u32,
    pub target: H,
}
#[repr(C)]
pub(super) struct RawHeader {
    pub kind: u32,
    pub size: u32,
    pub device: H,
    pub wparam: W,
}
#[repr(C)]
pub(super) struct RawMouse {
    pub flags: u16,
    pub pad: u16,
    pub buttons: u16,
    pub button_data: u16,
    pub raw_buttons: u32,
    pub dx: i32,
    pub dy: i32,
    pub extra: u32,
}
#[repr(C)]
pub(super) struct RawInput {
    pub header: RawHeader,
    pub mouse: RawMouse,
}
const _: [(); 16] = [(); size_of::<RawDevice>()];
const _: [(); 24] = [(); size_of::<RawHeader>()];
const _: [(); 24] = [(); size_of::<RawMouse>()];
const _: [(); 48] = [(); size_of::<RawInput>()];
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct KeyInput {
    pub(super) vk: u16,
    pub(super) scan: u16,
    pub(super) flags: u32,
    pub(super) time: u32,
    pub(super) extra: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct MouseInput {
    pub(super) dx: i32,
    pub(super) dy: i32,
    pub(super) data: u32,
    pub(super) flags: u32,
    pub(super) time: u32,
    pub(super) extra: usize,
}
#[repr(C)]
pub(super) union InputData {
    pub(super) key: KeyInput,
    pub(super) mouse: MouseInput,
}
#[repr(C)]
pub(super) struct Input {
    pub(super) kind: u32,
    pub(super) data: InputData,
}
#[repr(C)]
pub(super) struct OpenFile {
    pub(super) size: u32,
    pub(super) owner: H,
    pub(super) instance: H,
    pub(super) filter: *const u16,
    pub(super) custom: *mut u16,
    pub(super) max_custom: u32,
    pub(super) filter_index: u32,
    pub(super) file: *mut u16,
    pub(super) max_file: u32,
    pub(super) title_file: *mut u16,
    pub(super) max_title: u32,
    pub(super) initial_dir: *const u16,
    pub(super) title: *const u16,
    pub(super) flags: u32,
    pub(super) file_offset: u16,
    pub(super) extension: u16,
    pub(super) default_ext: *const u16,
    pub(super) custom_data: L,
    pub(super) hook: usize,
    pub(super) template: *const u16,
    pub(super) reserved: *mut u8,
    pub(super) reserved2: u32,
    pub(super) flags_ex: u32,
}

#[link(name = "user32")]
extern "system" {
    pub(super) fn RegisterClassW(c: *const WndClass) -> u16;
    pub(super) fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        inst: H,
        param: *mut u8,
    ) -> H;
    pub(super) fn AdjustWindowRectExForDpi(
        r: *mut Rect,
        style: u32,
        menu: i32,
        ex: u32,
        dpi: u32,
    ) -> i32;
    pub(super) fn GetDpiForWindow(h: H) -> u32;
    pub(super) fn GetDpiForSystem() -> u32;
    pub(super) fn GetPropW(h: H, name: *const u16) -> H;
    pub(super) fn SetPropW(h: H, name: *const u16, value: H) -> i32;
    pub(super) fn GetWindow(h: H, cmd: u32) -> H;
    pub(super) fn ScreenToClient(h: H, p: *mut Point) -> i32;
    pub(super) fn DefWindowProcW(h: H, m: u32, w: W, l: L) -> L;
    pub(super) fn ShowWindow(h: H, cmd: i32) -> i32;
    pub(super) fn UpdateWindow(h: H) -> i32;
    pub(super) fn DestroyWindow(h: H) -> i32;
    pub(super) fn LoadCursorW(inst: H, name: *const u16) -> H;
    pub(super) fn LoadIconW(inst: H, name: *const u16) -> H;
    pub(super) fn PeekMessageW(m: *mut Msg, h: H, min: u32, max: u32, flags: u32) -> i32;
    pub(super) fn TranslateMessage(m: *const Msg) -> i32;
    pub(super) fn DispatchMessageW(m: *const Msg) -> L;
    pub(super) fn PostQuitMessage(code: i32);
    pub(super) fn PostMessageW(h: H, m: u32, w: W, l: L) -> i32;
    pub(super) fn MsgWaitForMultipleObjectsEx(
        n: u32,
        handles: *const H,
        ms: u32,
        mask: u32,
        flags: u32,
    ) -> u32;
    pub(super) fn SetWindowsHookExW(id: i32, cb: Option<Hook>, module: H, tid: u32) -> H;
    pub(super) fn UnhookWindowsHookEx(h: H) -> i32;
    pub(super) fn CallNextHookEx(h: H, c: i32, w: W, l: L) -> L;
    pub(super) fn RegisterHotKey(h: H, id: i32, mods: u32, vk: u32) -> i32;
    pub(super) fn UnregisterHotKey(h: H, id: i32) -> i32;
    pub(super) fn GetAsyncKeyState(vk: i32) -> i16;
    pub(super) fn GetMessageTime() -> i32;
    pub(super) fn GetWindowRect(h: H, r: *mut Rect) -> i32;
    pub(super) fn MonitorFromWindow(h: H, flags: u32) -> H;
    pub(super) fn GetMonitorInfoW(monitor: H, info: *mut MonitorInfo) -> i32;
    pub(super) fn SetFocus(h: H) -> H;
    pub(super) fn GetFocus() -> H;
    pub(super) fn GetForegroundWindow() -> H;
    pub(super) fn SetForegroundWindow(h: H) -> i32;
    pub(super) fn WindowFromPhysicalPoint(p: Point) -> H;
    pub(super) fn GetAncestor(h: H, flag: u32) -> H;
    pub(super) fn IsWindow(h: H) -> i32;
    pub(super) fn GetPhysicalCursorPos(point: *mut Point) -> i32;
    pub(super) fn SetPhysicalCursorPos(x: i32, y: i32) -> i32;
    pub(super) fn RegisterRawInputDevices(devices: *const RawDevice, count: u32, size: u32) -> i32;
    pub(super) fn GetRawInputData(
        input: H,
        command: u32,
        data: *mut u8,
        size: *mut u32,
        header_size: u32,
    ) -> u32;
    pub(super) fn SetProcessDpiAwarenessContext(context: H) -> i32;
    pub(super) fn SetWindowPos(h: H, after: H, x: i32, y: i32, cx: i32, cy: i32, flags: u32)
        -> i32;
    pub(super) fn SendInput(n: u32, input: *const Input, size: i32) -> u32;
    pub(super) fn SetWindowTextW(h: H, text: *const u16) -> i32;
    pub(super) fn EnableWindow(h: H, enabled: i32) -> i32;
    pub(super) fn SendMessageW(h: H, msg: u32, w: W, l: L) -> L;

}
#[link(name = "kernel32")]
extern "system" {
    pub(super) fn GetModuleHandleW(name: *const u16) -> H;
    pub(super) fn GetModuleFileNameW(module: H, path: *mut u16, size: u32) -> u32;
    pub(super) fn QueryPerformanceCounter(v: *mut i64) -> i32;
    pub(super) fn QueryPerformanceFrequency(v: *mut i64) -> i32;
    pub(super) fn GetTickCount() -> u32;
    pub(super) fn ExitProcess(code: u32) -> !;
    pub(super) fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sec: *mut u8,
        creation: u32,
        attrs: u32,
        template: H,
    ) -> H;
    pub(super) fn ReadFile(h: H, buf: *mut u8, len: u32, n: *mut u32, over: *mut u8) -> i32;
    pub(super) fn WriteFile(h: H, buf: *const u8, len: u32, n: *mut u32, over: *mut u8) -> i32;
    pub(super) fn CloseHandle(h: H) -> i32;
    pub(super) fn FlushFileBuffers(h: H) -> i32;
    pub(super) fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    pub(super) fn DeleteFileW(path: *const u16) -> i32;
}
#[repr(C)]
pub(super) struct CommonControls {
    pub size: u32,
    pub classes: u32,
}
#[link(name = "comctl32")]
extern "system" {
    pub(super) fn InitCommonControlsEx(controls: *const CommonControls) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub(super) fn GetStockObject(id: i32) -> H;
}
#[link(name = "comdlg32")]
extern "system" {
    pub(super) fn GetOpenFileNameW(f: *mut OpenFile) -> i32;
    pub(super) fn GetSaveFileNameW(f: *mut OpenFile) -> i32;
    pub(super) fn CommDlgExtendedError() -> u32;
}
#[link(name = "winmm")]
extern "system" {
    pub(super) fn timeBeginPeriod(ms: u32) -> u32;
    pub(super) fn timeEndPeriod(ms: u32) -> u32;
}

#[repr(C)]
pub(super) struct DrawItem {
    pub kind: u32,
    pub id: u32,
    pub item: u32,
    pub action: u32,
    pub state: u32,
    pub window: H,
    pub dc: H,
    pub rect: Rect,
    pub data: usize,
}
const _: [(); 64] = [(); size_of::<DrawItem>()];
#[link(name = "user32")]
extern "system" {
    pub(super) fn IsDialogMessageW(h: H, msg: *mut Msg) -> i32;
    pub(super) fn GetWindowTextW(h: H, out: *mut u16, n: i32) -> i32;
    pub(super) fn GetDlgCtrlID(h: H) -> i32;
    pub(super) fn FillRect(dc: H, r: *const Rect, brush: H) -> i32;
    pub(super) fn DrawTextW(dc: H, s: *const u16, n: i32, r: *mut Rect, flags: u32) -> i32;
    pub(super) fn DrawFocusRect(dc: H, r: *const Rect) -> i32;
    pub(super) fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub(super) fn CreateFontW(
        height: i32,
        width: i32,
        esc: i32,
        angle: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        output: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> H;
    pub(super) fn SelectObject(dc: H, obj: H) -> H;
    pub(super) fn SetTextColor(dc: H, color: u32) -> u32;
    pub(super) fn SetDCBrushColor(dc: H, color: u32) -> u32;
    pub(super) fn SetDCPenColor(dc: H, color: u32) -> u32;
    pub(super) fn SetBkColor(dc: H, color: u32) -> u32;
    pub(super) fn CreateSolidBrush(color: u32) -> H;
    pub(super) fn RoundRect(
        dc: H,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    pub(super) fn GetTextExtentPoint32W(
        dc: H,
        text: *const u16,
        count: i32,
        size: *mut Size,
    ) -> i32;
    pub(super) fn SetBkMode(dc: H, mode: i32) -> i32;
    pub(super) fn DeleteObject(obj: H) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    pub(super) fn DwmSetWindowAttribute(h: H, attribute: u32, value: *const u8, bytes: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub(super) fn VirtualAlloc(base: *mut u8, size: usize, kind: u32, protect: u32) -> *mut u8;
    pub(super) fn VirtualFree(base: *mut u8, size: usize, kind: u32) -> i32;
}
