#![cfg_attr(not(test), no_std, no_main)]
#![cfg_attr(test, allow(dead_code, unused_imports))]
#![allow(non_snake_case)]
#![cfg_attr(
    not(all(target_os = "windows", target_arch = "x86_64")),
    allow(dead_code)
)]
#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
compile_error!("MacroTask currently targets x86_64-pc-windows-msvc.");

use core::{
    mem::size_of,
    panic::PanicInfo,
    ptr::{addr_of_mut, null, null_mut, read, write},
};

const fn wide<const N: usize>(s: &[u8]) -> [u16; N] {
    let mut result = [0u16; N];
    let mut i = 0;
    while i < s.len() {
        result[i] = s[i] as u16;
        i += 1;
    }
    result
}
macro_rules! w {
    ($s:literal) => {{
        static TEXT: [u16; $s.len() + 1] = wide::<{ $s.len() + 1 }>($s.as_bytes());
        TEXT.as_ptr()
    }};
}

mod app;
mod builder;
mod builder_native;
mod workflow;
use builder::*;
#[cfg(test)]
mod checks;
mod editor;
use editor::*;
mod clicker;
mod macro_file;
mod playback;
mod recorder;
#[cfg(not(test))]
mod runtime;
mod settings;
mod shortcuts;
#[cfg(test)]
use checks::{
    now, CallNextHookEx, DefWindowProcW, GetAncestor, GetAsyncKeyState, GetForegroundWindow,
    GetMessageTime, GetPhysicalCursorPos, GetRawInputData, GetTickCount, PeekMessageW,
    RegisterHotKey, RegisterRawInputDevices, SendInput, SetPhysicalCursorPos, SetWindowsHookExW,
    UnhookWindowsHookEx, UnregisterHotKey, WindowFromPhysicalPoint,
};
mod startup;
mod state;
mod theme;
mod tray;
mod ui;
mod win32;

use clicker::*;
use macro_file::*;
use playback::*;
use recorder::*;
use settings::*;
use shortcuts::*;
use startup::*;
use state::*;
use theme::*;
use tray::*;
use ui::*;
use win32::*;

const _: [(); 40] = [(); size_of::<Input>()];
const _: [(); 152] = [(); size_of::<OpenFile>()];
