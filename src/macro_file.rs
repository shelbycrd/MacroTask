use super::*;
pub(super) unsafe fn valid(e: Event, prev: u32) -> bool {
    if e.t < prev || e.t > MAX_MS {
        return false;
    }
    match e.kind {
        1 => {
            (1..=254).contains(&e.a)
                && !(0x77..=0x79).contains(&e.a)
                && (0..=65535).contains(&e.b)
                && e.c & !0x81 == 0
        }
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
pub(super) unsafe fn file_dialog(save: bool) {
    if MODE != 0 || (save && COUNT == 0) {
        return;
    }
    write(addr_of_mut!(PATH).cast::<u16>(), 0);
    let mut f: OpenFile = core::mem::zeroed();
    f.size = size_of::<OpenFile>() as u32;
    f.owner = MAIN;
    f.filter = w!("MacroTask macros (*.loop)\0*.loop\0All files\0*.*\0");
    f.filter_index = 1;
    f.file = addr_of_mut!(PATH).cast::<u16>();
    f.max_file = 1024;
    f.default_ext = w!("loop");
    f.flags = 0x80000 | 0x800 | 0x4 | 0x8 | if save { 2 } else { 0x1000 };
    DIALOG = true;
    let ok = if save {
        GetSaveFileNameW(&mut f)
    } else {
        GetOpenFileNameW(&mut f)
    };
    DIALOG = false;
    if ok == 0 {
        if CommDlgExtendedError() != 0 {
            status(w!("File dialog failed"));
        }
        return;
    }
    let h = CreateFileW(
        f.file,
        if save { 0x40000000 } else { 0x80000000 },
        if save { 0 } else { 1 },
        null_mut(),
        if save { 2 } else { 3 },
        0x80,
        0,
    );
    if h == -1 {
        status(w!("Cannot open file"));
        return;
    }
    if save {
        let header = [MAGIC, COUNT as u32];
        let ok = write_exact(h, header.as_ptr().cast(), 8)
            && write_exact(h, addr_of!(EVENTS).cast(), (COUNT * 20) as u32);
        CloseHandle(h);
        status(if ok {
            w!("Macro saved")
        } else {
            w!("Save failed")
        });
        return;
    }
    let mut header = [0u32; 2];
    let mut ok = read_exact(h, header.as_mut_ptr().cast(), 8);
    let count = header[1] as usize;
    ok = ok && header[0] == MAGIC && count > 0 && count <= MAX;
    if ok {
        ok = read_exact(h, addr_of_mut!(LOADING).cast(), (count * 20) as u32);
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
            let e = read(addr_of!(LOADING).cast::<Event>().add(i));
            if !valid(e, last) {
                ok = false;
                break;
            }
            last = e.t;
        }
    }
    if !ok {
        status(w!("Invalid or unsupported macro"));
        return;
    }
    for i in 0..count {
        write(
            addr_of_mut!(EVENTS).cast::<Event>().add(i),
            read(addr_of!(LOADING).cast::<Event>().add(i)),
        );
    }
    COUNT = count;
    refresh();
    ready();
}
