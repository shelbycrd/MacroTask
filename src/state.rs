use super::*;
pub(super) const MAX: usize = 100_000;
pub(super) const MAX_MS: u32 = 86_400_000;
pub(super) const RELATIVE_MOVE: u32 = 2;
pub(super) const POSITION_ANCHOR: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Event {
    pub(super) t: u32,
    pub(super) kind: u32,
    pub(super) a: i32,
    pub(super) b: i32,
    pub(super) c: u32,
}
const _: [(); 20] = [(); size_of::<Event>()];
// Allocate before starting capture, never from a hook. Windows reclaims the active buffer at exit.
pub(super) static mut EVENTS: *mut Event = null_mut();
pub(super) unsafe fn allocate_events() -> *mut Event {
    // The extra tick array is in-memory metadata only; it allows a stop
    // hotkey to exclude already-delivered events newer than that hotkey.
    VirtualAlloc(
        null_mut(),
        MAX * (size_of::<Event>() + size_of::<u32>()),
        0x3000,
        4,
    )
    .cast()
}
pub(super) unsafe fn capture_ticks() -> *mut u32 {
    EVENTS.add(MAX).cast()
}
pub(super) static mut PATH: [u16; 1024] = [0; 1024];
pub(super) static mut COUNT: usize = 0;
pub(super) static mut MODE: u8 = 0; // 0 idle, 1 recording, 2 playback, 3 auto clicker
pub(super) static mut MAIN: H = 0;
pub(super) static mut INST: H = 0;
pub(super) static mut PREV: H = 0;
pub(super) static mut KEY_HOOK: H = 0;
pub(super) static mut MOUSE_HOOK: H = 0;
pub(super) static mut RAW_REGISTERED: bool = false;
// Hybrid is the sole production capture mode; the absolute capture branch
// remains available to the isolated regression harness.
#[cfg(not(test))]
pub(super) const HYBRID: bool = true;
#[cfg(test)]
pub(super) static mut HYBRID: bool = true;
pub(super) static mut MACRO_HYBRID: bool = false; // encoding of the active recording
pub(super) static mut HAS_DURATION: bool = false; // v3 captures retain the stop time
pub(super) static mut DURATION: u32 = 0;
pub(super) static mut STOPPING: bool = false;
pub(super) static mut REC: H = 0;
pub(super) static mut PLAY: H = 0;
pub(super) static mut SPEED_BTN: H = 0;
pub(super) static mut LOOP_BTN: H = 0;
pub(super) static mut SETTINGS_BTN: H = 0;
pub(super) static mut CLICKER_BTN: H = 0;
pub(super) static mut SETTINGS: H = 0;
pub(super) static mut STATUS: H = 0;
pub(super) static mut FREQ: i64 = 1;
pub(super) static mut START: u64 = 0;
pub(super) static mut INDEX: usize = 0;
pub(super) static mut SPEED: u32 = 100;
pub(super) static mut REPEAT: u32 = 0; // zero means continuous playback
pub(super) static mut REMAINING: u32 = 0;
pub(super) static mut PINNED: bool = true;
pub(super) static mut DIALOG: bool = false;
pub(super) static mut LIMIT_POSTED: bool = false;
pub(super) static mut TIMER: bool = false;
pub(super) static mut KEYS: [u32; 256] = [0; 256];
pub(super) static mut BUTTONS: u32 = 0;
pub(super) static mut FINAL_DELAY: bool = false;
pub(super) static mut HOTKEYS: bool = false;
pub(super) static mut STOP_HOTKEY: bool = false;

pub(super) unsafe fn now() -> u64 {
    let mut q = 0;
    QueryPerformanceCounter(&mut q);
    ((q / FREQ) as u64) * 1000 + (((q % FREQ) as u64) * 1000) / (FREQ as u64)
}
pub(super) unsafe fn event(i: usize) -> Event {
    read(EVENTS.add(i))
}

pub(super) static mut LAST_SECOND: usize = 0;
