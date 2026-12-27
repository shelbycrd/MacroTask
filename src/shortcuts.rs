//! Global shortcuts and protection against replaying our own controls.
use super::*;

pub(super) const DEFAULT_BINDINGS: [u16; 3] = [0x77, 0x78, 0x79];
pub(super) static mut BINDINGS: [u16; 3] = DEFAULT_BINDINGS;
static mut ACTIVE: [bool; 3] = [false; 3];
static mut REC_DOWN: [bool; 256] = [false; 256];
static mut START_MODIFIERS: u16 = 0;

// Native hot-key control encoding: low byte VK; high byte Shift/Ctrl/Alt.
// F12 is reserved by Windows. Ordinary keys require Ctrl or Alt so a
// shortcut cannot break normal typing just by being installed.
pub(super) fn valid_bindings(keys: [u16; 3]) -> bool {
    if keys[0] == keys[1] {
        return false;
    }
    keys.iter().copied().all(valid_binding)
}

pub(super) fn valid_binding(key: u16) -> bool {
    let vk = key & 0xff;
    let mods = key >> 8;
    let function = (0x70..=0x7a).contains(&vk) || (0x7c..=0x87).contains(&vk);
    let ordinary = (0x30..=0x39).contains(&vk)
        || (0x41..=0x5a).contains(&vk)
        || (0x21..=0x28).contains(&vk)
        || vk == 0x20
        || vk == 0x2d
        || vk == 0x2e;
    mods <= 7 && (function || (ordinary && mods & 6 != 0))
}

pub(super) fn windows_mods(key: u16) -> u32 {
    let m = (key >> 8) as u32;
    ((m & 1) << 2) | (m & 2) | ((m & 4) >> 2)
}

pub(super) unsafe fn unregister_shortcuts() {
    for i in 0..3 {
        if ACTIVE[i] {
            UnregisterHotKey(MAIN, 101 + i as i32);
        }
        ACTIVE[i] = false;
    }
    HOTKEYS = false;
    STOP_HOTKEY = false;
}

pub(super) unsafe fn register_shortcuts(keys: [u16; 3]) -> bool {
    unregister_shortcuts();
    if !valid_bindings(keys) {
        return false;
    }
    for (i, key) in keys.iter().copied().enumerate() {
        if i == 2 && (key == keys[0] || key == keys[1]) {
            continue; // shared Stop uses the existing Record or Play registration
        }
        ACTIVE[i] = RegisterHotKey(
            MAIN,
            101 + i as i32,
            0x4000 | windows_mods(key),
            (key & 0xff) as u32,
        ) != 0;
    }
    STOP_HOTKEY =
        ACTIVE[2] || (keys[2] == keys[0] && ACTIVE[0]) || (keys[2] == keys[1] && ACTIVE[1]);
    HOTKEYS = ACTIVE[0] && ACTIVE[1] && STOP_HOTKEY;
    HOTKEYS
}

pub(super) unsafe fn shortcut_failure() -> usize {
    if !ACTIVE[0] {
        0
    } else if !ACTIVE[1] {
        1
    } else {
        2
    }
}

// At idle, the shared binding starts its assigned action. While running,
// the Stop binding takes priority, including when shared with the other action.
pub(super) fn hotkey_action(keys: [u16; 3], mode: u32, id: W) -> u32 {
    if mode != 0 && (101..=103).contains(&id) && keys[id - 101] == keys[2] {
        103
    } else {
        id as u32
    }
}

pub(super) unsafe fn valid_hotkey_message(id: W, data: L) -> bool {
    !DIALOG && registered_hotkey_message(id, data)
}
pub(super) unsafe fn registered_hotkey_message(id: W, data: L) -> bool {
    if !(101..=103).contains(&id) {
        return false;
    }
    let i = id - 101;
    let key = BINDINGS[i];
    ACTIVE[i]
        && (data as u32 >> 16) == (key & 0xff) as u32
        && (data as u32 & 7) == windows_mods(key)
}

unsafe fn physical_mods() -> u16 {
    let mut mods = 0;
    for (vk, flag) in [(0x10, 1), (0x11, 2), (0x12, 4)] {
        if GetAsyncKeyState(vk) < 0 {
            mods |= flag;
        }
    }
    mods
}

unsafe fn binding_matches(vk: u32, mods: u16) -> bool {
    let active = ACTIVE;
    active
        .iter()
        .enumerate()
        .any(|(i, &active)| active && BINDINGS[i] == (vk as u16 | (mods << 8)))
}

pub(super) unsafe fn reset_capture_keys() {
    REC_DOWN = [false; 256];
    START_MODIFIERS = 0;
}

pub(super) unsafe fn record_binding_matches(vk: u32) -> bool {
    let binding = BINDINGS[0];
    ACTIVE[0] && (binding & 0xff) as u32 == vk && binding == (vk as u16 | (physical_mods() << 8))
}

pub(super) unsafe fn suppress_start_modifiers(mods: u16) {
    START_MODIFIERS = mods;
}

// Do not record a configured control chord or the release of the starting
// shortcut. Plain letters remain recordable even if Ctrl+letter is bound.
pub(super) unsafe fn allow_capture_key(vk: u32, up: bool) -> bool {
    if vk > 254 || vk == 0 {
        return false;
    }
    let modifier = match vk {
        0x10 | 0xa0 | 0xa1 => 1,
        0x11 | 0xa2 | 0xa3 => 2,
        0x12 | 0xa4 | 0xa5 => 4,
        _ => 0,
    };
    if START_MODIFIERS & modifier != 0 {
        if up {
            START_MODIFIERS &= !modifier;
        }
        return false;
    }
    let active = ACTIVE;
    let assigned = active
        .iter()
        .enumerate()
        .any(|(i, &active)| active && BINDINGS[i] & 0xff == vk as u16);
    if !assigned {
        return true;
    }
    if up {
        let was_down = REC_DOWN[vk as usize];
        REC_DOWN[vk as usize] = false;
        return was_down;
    }
    if binding_matches(vk, physical_mods()) {
        return false;
    }
    REC_DOWN[vk as usize] = true;
    true
}

pub(super) unsafe fn macro_uses_shortcut() -> bool {
    let mut held = [false; 256];
    for i in 0..COUNT {
        let e = event(i);
        if e.kind != 1 || !(1..=254).contains(&e.a) {
            continue;
        }
        let up = e.c & 0x80 != 0;
        let mods = (held[0x10] || held[0xa0] || held[0xa1]) as u16
            | (((held[0x11] || held[0xa2] || held[0xa3]) as u16) << 1)
            | (((held[0x12] || held[0xa4] || held[0xa5]) as u16) << 2);
        if !up && binding_matches(e.a as u32, mods) {
            return true;
        }
        held[e.a as usize] = !up;
    }
    false
}

pub(super) unsafe fn would_trigger_shortcut(vk: u32) -> bool {
    binding_matches(vk, physical_mods())
}
