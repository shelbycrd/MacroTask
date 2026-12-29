use super::*;
pub(super) unsafe fn valid(e: Event, prev: u32, hybrid: bool) -> bool {
    if e.t < prev || e.t > MAX_MS {
        return false;
    }
    match e.kind {
        RELATIVE_MOVE => hybrid && e.c == 0 && (e.a != 0 || e.b != 0),
        POSITION_ANCHOR => hybrid && e.c == 0,
        1 => (1..=254).contains(&e.a) && (0..=65535).contains(&e.b) && e.c & !0x81 == 0,
        0x200 | 0x201 | 0x202 | 0x204 | 0x205 | 0x207 | 0x208 | 0x20a | 0x20e => true,
        0x20b | 0x20c => matches!(e.c >> 16, 1 | 2),
        _ => false,
    }
}
pub(super) unsafe fn read_exact(h: H, buf: *mut u8, len: u32) -> bool {
    let mut n = 0;
    ReadFile(h, buf, len, &mut n, null_mut()) != 0 && n == len
}
pub(super) unsafe fn write_exact(h: H, buf: *const u8, len: u32) -> bool {
    let mut n = 0;
    WriteFile(h, buf, len, &mut n, null_mut()) != 0 && n == len
}
const MAGIC: u32 = 0x31504f4c; // LOP1
const MAGIC_HYBRID: u32 = 0x32504f4c; // LOP2
const MAGIC_DURATION: u32 = 0x33504f4c; // LOP3
pub(super) unsafe fn file_dialog(save: bool) {
    if MODE != 0 || (save && COUNT == 0) {
        return;
    }
    write(addr_of_mut!(PATH).cast::<u16>(), 0);
    let mut f: OpenFile = core::mem::zeroed();
    f.size = size_of::<OpenFile>() as u32;
    f.owner = if SETTINGS != 0 { SETTINGS } else { MAIN };
    f.filter = w!("MacroTask macros (*.loop)\0*.loop\0All files\0*.*\0");
    f.filter_index = 1;
    f.file = addr_of_mut!(PATH).cast::<u16>();
    f.max_file = 1024;
    f.default_ext = w!("loop");
    f.flags = 0x80000 | 0x800 | 0x4 | 0x8 | if save { 2 } else { 0x1000 };
    let previous_dialog = DIALOG;
    DIALOG = true;
    let ok = if save {
        GetSaveFileNameW(&mut f)
    } else {
        GetOpenFileNameW(&mut f)
    };
    DIALOG = previous_dialog;
    if ok == 0 {
        if CommDlgExtendedError() != 0 {
            status(w!("File dialog failed"));
        }
        return;
    }
    if transfer(f.file, save) {
        remember_path();
    }
}
pub(super) unsafe fn transfer(path: *const u16, save: bool) -> bool {
    let h = CreateFileW(
        path,
        if save { 0x40000000 } else { 0x80000000 },
        if save { 0 } else { 1 },
        null_mut(),
        if save { 2 } else { 3 },
        0x80,
        0,
    );
    if h == -1 {
        status(w!("Cannot open file"));
        return false;
    }
    if save {
        let header = [
            if HAS_DURATION {
                MAGIC_DURATION
            } else if MACRO_HYBRID {
                MAGIC_HYBRID
            } else {
                MAGIC
            },
            COUNT as u32,
            DURATION,
            MACRO_HYBRID as u32,
        ];
        let ok = write_exact(h, header.as_ptr().cast(), if HAS_DURATION { 16 } else { 8 })
            && write_exact(h, EVENTS.cast(), (COUNT * 20) as u32);
        CloseHandle(h);
        status(if ok {
            w!("Macro saved")
        } else {
            w!("Save failed")
        });
        return ok;
    }
    let loaded = match read_recording(h) {
        Ok(m) => m,
        Err(message) => {
            status(message);
            return false;
        }
    };
    if !EVENTS.is_null() {
        VirtualFree(EVENTS.cast(), 0, 0x8000);
    }
    EVENTS = loaded.events;
    COUNT = loaded.count;
    MACRO_HYBRID = loaded.hybrid;
    HAS_DURATION = loaded.has_duration;
    DURATION = loaded.duration;
    refresh();
    if SETTINGS != 0 {
        status(w!("Recording opened"));
    } else {
        ready();
    }
    true
}

pub(super) struct LoadedMacro {
    pub events: *mut Event,
    pub count: usize,
    pub duration: u32,
    pub hybrid: bool,
    pub has_duration: bool,
}

// Takes ownership of the open handle and closes it on every path.
pub(super) unsafe fn read_recording(h: H) -> Result<LoadedMacro, *const u16> {
    let mut header = [0u32; 2];
    let mut ok = read_exact(h, header.as_mut_ptr().cast(), 8);
    let count = header[1] as usize;
    let duration_format = header[0] == MAGIC_DURATION;
    let mut hybrid = header[0] == MAGIC_HYBRID;
    ok = ok && (header[0] == MAGIC || hybrid || duration_format) && count > 0 && count <= MAX;
    let mut duration = 0;
    if ok && duration_format {
        let mut meta = [0u32; 2];
        ok = read_exact(h, meta.as_mut_ptr().cast(), 8) && meta[0] <= MAX_MS && meta[1] <= 1;
        duration = meta[0];
        hybrid = meta[1] == 1;
    }
    let staging = if ok { allocate_events() } else { null_mut() };
    if ok && staging.is_null() {
        CloseHandle(h);
        return Err(w!("Insufficient memory"));
    }
    if ok {
        ok = read_exact(h, staging.cast(), (count * 20) as u32);
    }
    if ok {
        let mut tail = 0u8;
        let mut n = 0;
        ok = ReadFile(h, &mut tail, 1, &mut n, null_mut()) != 0 && n == 0;
    }
    CloseHandle(h);
    if ok {
        let mut last = 0;
        for i in 0..count {
            let e = read(staging.add(i));
            if !valid(e, last, hybrid) {
                ok = false;
                break;
            }
            last = e.t;
        }
        if duration_format {
            ok = ok && duration >= last;
        } else {
            duration = last;
        }
    }
    if !ok {
        if !staging.is_null() {
            VirtualFree(staging.cast(), 0, 0x8000);
        }
        return Err(w!("Invalid or unsupported macro"));
    }
    Ok(LoadedMacro {
        events: staging,
        count,
        duration,
        hybrid,
        has_duration: duration_format,
    })
}

// Three session-only paths. Only a successful explicit Open/Save/Reopen
// updates the list. No disk history or filesystem probes on startup.
type PathBuf16 = [u16; 1024];
static mut RECENT: [PathBuf16; 3] = [[0; 1024]; 3];
fn promote(paths: &mut [PathBuf16; 3], path: &PathBuf16) {
    let len = path.iter().position(|&u| u == 0).unwrap_or(0);
    if len == 0 {
        return;
    }
    let i = paths
        .iter()
        .position(|p| p[..=len] == path[..=len])
        .unwrap_or(2);
    paths.copy_within(0..i, 1);
    paths[0][..=len].copy_from_slice(&path[..=len]);
}
unsafe fn remember_path() {
    promote(&mut *addr_of_mut!(RECENT), &*addr_of_mut!(PATH));
}
pub(super) unsafe fn fill_recent(combo: H) {
    SendMessageW(combo, 0x14b, 0, 0); // CB_RESETCONTENT
    for i in 0..3 {
        let path = addr_of_mut!(RECENT[i]).cast::<u16>();
        if *path == 0 {
            break;
        }
        if SendMessageW(combo, 0x143, 0, path as L) < 0 {
            break;
        }
    }
    SendMessageW(combo, 0x14e, 0, 0);
}
pub(super) unsafe fn reopen_recent(combo: H) {
    let index = SendMessageW(combo, 0x147, 0, 0) as usize;
    if index >= 3 || MODE != 0 || RECENT[index][0] == 0 {
        return;
    }
    let path = addr_of_mut!(RECENT[index]);
    if transfer(path.cast(), false) {
        core::ptr::copy_nonoverlapping(path, addr_of_mut!(PATH), 1);
        remember_path();
    }
}
#[test]
fn session_history() {
    let mut paths = [[0u16; 1024]; 3];
    let mut path = [0u16; 1024];
    for c in [65, 66, 67, 68, 66] {
        path[0] = c;
        path[3] = c + 1;
        promote(&mut paths, &path);
    }
    assert_eq!(paths.map(|p| p[0]), [66, 68, 67]);
    path[0] = 0;
    promote(&mut paths, &path);
    assert_eq!(paths[0][0], 66);
}
