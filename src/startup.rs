use super::*;

const HKCU: H = -2147483647;
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE: *const u16 = w!("MacroTask");
const ARG: &[u8] = b" --startup-to-tray";
const FLAG: &[u8] = b"--startup-to-tray";

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: H, sub: *const u16, options: u32, access: u32, out: *mut H) -> i32;
    fn RegCreateKeyExW(
        key: H,
        sub: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        access: u32,
        security: *mut u8,
        out: *mut H,
        disposition: *mut u32,
    ) -> i32;
    fn RegQueryValueExW(
        key: H,
        value: *const u16,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        bytes: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        key: H,
        value: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        bytes: u32,
    ) -> i32;
    fn RegDeleteValueW(key: H, value: *const u16) -> i32;
    fn RegCloseKey(key: H) -> i32;
    #[cfg(test)]
    fn RegDeleteKeyW(key: H, sub: *const u16) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn CommandLineToArgvW(cmd: *const u16, count: *mut i32) -> *mut *mut u16;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCommandLineW() -> *const u16;
    fn LocalFree(mem: H) -> H;
}

// Run registry command lines are limited to 260 characters. Refuse truncation.
fn command(path: &[u16], out: &mut [u16; 261]) -> Option<usize> {
    let n = path.len();
    let end = n + 2 + ARG.len();
    if n == 0 || end >= out.len() || path.iter().any(|&c| c == 0 || c == 34) {
        return None;
    }
    out[0] = 34;
    out[1..1 + n].copy_from_slice(path);
    out[n + 1] = 34;
    for (i, &c) in ARG.iter().enumerate() {
        out[n + 2 + i] = c as u16;
    }
    out[end] = 0;
    Some(end + 1)
}

unsafe fn current_command(out: &mut [u16; 261]) -> Option<usize> {
    let mut path = [0u16; 261];
    let n = GetModuleFileNameW(0, path.as_mut_ptr(), path.len() as u32) as usize;
    if n >= path.len() {
        return None;
    }
    command(&path[..n], out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartupState {
    Off,
    Current,
    Other,
    Error,
}

unsafe fn registry_state(sub: *const u16, expected: &[u16]) -> StartupState {
    let mut key = 0;
    let result = RegOpenKeyExW(HKCU, sub, 0, 1, &mut key);
    if result == 2 {
        return StartupState::Off;
    }
    if result != 0 {
        return StartupState::Error;
    }
    let mut buf = [0u16; 261];
    let mut bytes = size_of::<[u16; 261]>() as u32;
    let mut kind = 0;
    let result = RegQueryValueExW(
        key,
        VALUE,
        null_mut(),
        &mut kind,
        buf.as_mut_ptr().cast(),
        &mut bytes,
    );
    RegCloseKey(key);
    match result {
        2 => StartupState::Off,
        0 if kind == 1
            && bytes as usize == expected.len() * 2
            && !expected.is_empty()
            && buf[..expected.len()] == *expected =>
        {
            StartupState::Current
        }
        0 | 234 => StartupState::Other,
        _ => StartupState::Error,
    }
}

unsafe fn set_registration(sub: *const u16, value: Option<&[u16]>) -> bool {
    let mut key = 0;
    let result = if value.is_some() {
        RegCreateKeyExW(
            HKCU,
            sub,
            0,
            null_mut(),
            0,
            2,
            null_mut(),
            &mut key,
            null_mut(),
        )
    } else {
        RegOpenKeyExW(HKCU, sub, 0, 2, &mut key)
    };
    if value.is_none() && result == 2 {
        return true;
    }
    if result != 0 {
        return false;
    }
    let result = match value {
        Some(command) => RegSetValueExW(
            key,
            VALUE,
            0,
            1,
            command.as_ptr().cast(),
            (command.len() * 2) as u32,
        ),
        None => RegDeleteValueW(key, VALUE),
    };
    RegCloseKey(key);
    result == 0 || (value.is_none() && result == 2)
}

pub(super) unsafe fn startup_state() -> StartupState {
    let mut buf = [0u16; 261];
    let n = current_command(&mut buf).unwrap_or(0);
    registry_state(RUN, &buf[..n])
}

pub(super) unsafe fn set_startup(enable: bool) -> bool {
    if enable {
        let mut buf = [0u16; 261];
        let Some(n) = current_command(&mut buf) else {
            return false;
        };
        set_registration(RUN, Some(&buf[..n])) && startup_state() == StartupState::Current
    } else {
        set_registration(RUN, None) && startup_state() == StartupState::Off
    }
}

pub(super) unsafe fn startup_mode() -> bool {
    let mut count = 0;
    let args = CommandLineToArgvW(GetCommandLineW(), &mut count);
    if args.is_null() {
        return false;
    }
    let mut found = false;
    if count == 2 {
        let text = *args.add(1);
        found = FLAG.iter().enumerate().all(|(i, &c)| {
            // all short-circuits when the first NUL or mismatched char is reached.
            *text.add(i) == c as u16
        }) && *text.add(FLAG.len()) == 0;
    }
    LocalFree(args as H);
    found
}

#[cfg(test)]
#[test]
#[ignore = "requires current-user registry write permission; disposable key only"]
fn startup_registration_disposable_roundtrip() {
    use std::os::windows::ffi::OsStrExt;
    let sub: Vec<u16> = std::ffi::OsStr::new(&format!(
        "Software\\MacroTask-QA-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
    .encode_wide()
    .chain(Some(0))
    .collect();
    struct Cleanup(Vec<u16>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            unsafe {
                set_registration(self.0.as_ptr(), None);
                RegDeleteKeyW(HKCU, self.0.as_ptr());
            }
        }
    }
    let cleanup = Cleanup(sub);
    let sub = cleanup.0.as_ptr();
    let path: Vec<u16> = std::ffi::OsStr::new("C:\\Macro Task\\MacroTask.exe")
        .encode_wide()
        .collect();
    let mut buf = [0; 261];
    let n = command(&path, &mut buf).unwrap();
    assert_eq!(
        String::from_utf16(&buf[..n - 1]).unwrap(),
        "\"C:\\Macro Task\\MacroTask.exe\" --startup-to-tray"
    );
    assert!(command(&[65; 260], &mut [0; 261]).is_none());
    assert!(command(&[34], &mut [0; 261]).is_none());
    let expected = &buf[..n];
    unsafe {
        assert_eq!(registry_state(sub, expected), StartupState::Off);
        assert!(set_registration(sub, Some(expected)));
        assert_eq!(registry_state(sub, expected), StartupState::Current);
        assert_eq!(registry_state(sub, &[]), StartupState::Other);
        assert!(set_registration(sub, None));
        assert!(set_registration(sub, None));
        assert_eq!(registry_state(sub, expected), StartupState::Off);
    }
}

#[cfg(test)]
#[test]
fn startup_command_validation() {
    let path: Vec<u16> = "C:\\Macro Task\\MacroTask.exe".encode_utf16().collect();
    let mut buf = [0; 261];
    let n = command(&path, &mut buf).unwrap();
    assert_eq!(
        String::from_utf16(&buf[..n - 1]).unwrap(),
        "\"C:\\Macro Task\\MacroTask.exe\" --startup-to-tray"
    );
    assert_eq!(buf[n - 1], 0);
    assert!(command(&[65; 260], &mut buf).is_none());
    assert!(command(&[34], &mut buf).is_none());
    assert!(command(&[], &mut buf).is_none());
}
