// thread storage slots of std freed on library unload
use std::ffi::{CStr, c_char, c_void};
use std::mem::transmute;
use std::sync::atomic::{AtomicU64, Ordering};

// most slots of one process
const SLOTS: usize = 1088;
const BITS: usize = u64::BITS as usize;
const NONE: u32 = u32::MAX;

type TakeSlot = unsafe extern "system" fn() -> u32;
type FreeSlot = unsafe extern "system" fn(slot: u32) -> i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

static TAKEN: [AtomicU64; SLOTS / BITS] = [const { AtomicU64::new(0) }; SLOTS / BITS];

// std link to these in place of system ones
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
static __imp_TlsAlloc: TakeSlot = take;
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
static __imp_TlsFree: FreeSlot = free;

// null when missing
fn system(name: &CStr) -> *mut c_void {
    // SAFETY: both names end with zero
    unsafe { GetProcAddress(GetModuleHandleA(c"kernel32.dll".as_ptr()), name.as_ptr()) }
}

#[unsafe(export_name = "TlsAlloc")]
unsafe extern "system" fn take() -> u32 {
    let real: *mut c_void = system(c"TlsAlloc");
    if real.is_null() {
        return NONE;
    }

    // SAFETY: system function of this type
    let slot: u32 = unsafe { transmute::<*mut c_void, TakeSlot>(real)() };
    if let Some(word) = TAKEN.get(slot as usize / BITS) {
        word.fetch_or(1 << (slot as usize % BITS), Ordering::AcqRel);
    }
    slot
}

#[unsafe(export_name = "TlsFree")]
unsafe extern "system" fn free(slot: u32) -> i32 {
    if let Some(word) = TAKEN.get(slot as usize / BITS) {
        word.fetch_and(!(1 << (slot as usize % BITS)), Ordering::AcqRel);
    }

    let real: *mut c_void = system(c"TlsFree");
    if real.is_null() {
        return 0;
    }

    // SAFETY: system function of this type
    unsafe { transmute::<*mut c_void, FreeSlot>(real)(slot) }
}

// no thread local of library used after this
pub fn release() {
    for (index, word) in TAKEN.iter().enumerate() {
        let taken: u64 = word.load(Ordering::Acquire);
        for bit in (0..BITS).filter(|bit| taken & (1 << bit) != 0) {
            // SAFETY: slot came from take
            unsafe { free((index * BITS + bit) as u32) };
        }
    }
}
