// library entry that gives everything back on unload
use crate::{heap, slots};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

const DETACH: u32 = 0;
const ATTACH: u32 = 1;

unsafe extern "C" {
    fn atexit(hook: extern "C" fn()) -> i32;
}

// false when whole process ends
static UNLOADING: AtomicBool = AtomicBool::new(false);

// first hook run last after thread local destructors
extern "C" fn release() {
    if !UNLOADING.load(Ordering::Acquire) {
        return;
    }

    slots::release();

    heap::release();
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(_module: *mut c_void, reason: u32, reserved: *mut c_void) -> i32 {
    match reason {
        // SAFETY: hook lives as long as library
        ATTACH => i32::from(unsafe { atexit(release) } == 0),
        DETACH => {
            UNLOADING.store(reserved.is_null(), Ordering::Release);
            1
        }
        _ => 1,
    }
}
