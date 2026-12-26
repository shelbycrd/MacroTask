use super::{ExitProcess, PanicInfo};
use core::ffi::c_void;
#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    unsafe { ExitProcess(101) }
}

// Supply CRT memory primitives without introducing a C runtime dependency.
// Volatile byte accesses prevent LLVM from rewriting these bodies as calls to themselves.
#[no_mangle]
pub unsafe extern "C" fn memcpy(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    let d = dest.cast::<u8>();
    let s = src.cast::<u8>();
    for i in 0..n {
        core::ptr::write_volatile(d.add(i), core::ptr::read_volatile(s.add(i)));
    }
    dest
}
#[no_mangle]
pub unsafe extern "C" fn memset(dest: *mut c_void, v: i32, n: usize) -> *mut c_void {
    let d = dest.cast::<u8>();
    for i in 0..n {
        core::ptr::write_volatile(d.add(i), v as u8);
    }
    dest
}
#[no_mangle]
pub unsafe extern "C" fn memmove(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    let d = dest.cast::<u8>();
    let s = src.cast::<u8>();
    if (d as usize) < (s as usize) {
        memcpy(dest, src, n);
    } else {
        let mut i = n;
        while i != 0 {
            i -= 1;
            core::ptr::write_volatile(d.add(i), core::ptr::read_volatile(s.add(i)));
        }
    }
    dest
}
#[no_mangle]
pub unsafe extern "C" fn memcmp(left: *const c_void, right: *const c_void, n: usize) -> i32 {
    let a = left.cast::<u8>();
    let b = right.cast::<u8>();
    for i in 0..n {
        let d =
            core::ptr::read_volatile(a.add(i)) as i32 - core::ptr::read_volatile(b.add(i)) as i32;
        if d != 0 {
            return d;
        }
    }
    0
}
