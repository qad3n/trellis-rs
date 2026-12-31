// private heap freed on library unload
use std::alloc::{GlobalAlloc, Layout};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};

const ZEROED: u32 = 8;
// alignment of every heap block
const ALIGN: usize = 16;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn HeapCreate(options: u32, initial: usize, maximum: usize) -> *mut c_void;
    fn HeapDestroy(heap: *mut c_void) -> i32;
    fn HeapAlloc(heap: *mut c_void, flags: u32, size: usize) -> *mut c_void;
    fn HeapReAlloc(heap: *mut c_void, flags: u32, block: *mut c_void, size: usize) -> *mut c_void;
    fn HeapFree(heap: *mut c_void, flags: u32, block: *mut c_void) -> i32;
}

static HEAP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

struct Heap;

#[global_allocator]
static ALLOCATOR: Heap = Heap;

// null when system refuses one
fn heap() -> *mut c_void {
    let made: *mut c_void = HEAP.load(Ordering::Acquire);
    if !made.is_null() {
        return made;
    }

    // SAFETY: plain system call
    let fresh: *mut c_void = unsafe { HeapCreate(0, 0, 0) };
    match HEAP.compare_exchange(null_mut(), fresh, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => fresh,
        Err(other) => {
            // SAFETY: other thread was first and nobody saw this one
            unsafe { HeapDestroy(fresh) };
            other
        }
    }
}

fn take(flags: u32, layout: Layout) -> *mut u8 {
    let heap: *mut c_void = heap();
    if heap.is_null() {
        return null_mut();
    }

    if layout.align() <= ALIGN {
        // SAFETY: heap lives until library unloads
        return unsafe { HeapAlloc(heap, flags, layout.size()) }.cast();
    }

    // SAFETY: heap lives until library unloads
    let block: *mut u8 = unsafe { HeapAlloc(heap, flags, layout.size() + layout.align()) }.cast();
    if block.is_null() {
        return block;
    }

    // gap hold start of block
    let gap: usize = layout.align() - (block.addr() & (layout.align() - 1));
    // SAFETY: gap is no larger than room added for it
    unsafe {
        let aligned: *mut u8 = block.add(gap);
        aligned.cast::<*mut u8>().sub(1).write(block);
        aligned
    }
}

// SAFETY: every block comes from one heap that outlives all of them
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 { take(0, layout) }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 { take(ZEROED, layout) }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: take wrote start of block before aligned ones
        unsafe {
            let start: *mut u8 = if layout.align() <= ALIGN {
                block
            } else {
                block.cast::<*mut u8>().sub(1).read()
            };
            HeapFree(heap(), 0, start.cast());
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if layout.align() <= ALIGN {
            // SAFETY: block came from same heap
            return unsafe { HeapReAlloc(heap(), 0, block.cast(), size) }.cast();
        }

        // SAFETY: caller keeps size valid for this alignment
        let grown: Layout = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        let target: *mut u8 = take(0, grown);
        if !target.is_null() {
            // SAFETY: both blocks hold at least smaller size
            unsafe {
                target.copy_from_nonoverlapping(block, layout.size().min(size));

                self.dealloc(block, layout);
            }
        }
        target
    }
}

// nothing of library allocates after this
pub fn release() {
    let heap: *mut c_void = HEAP.swap(null_mut(), Ordering::AcqRel);
    if !heap.is_null() {
        // SAFETY: caller unloads library
        unsafe { HeapDestroy(heap) };
    }
}
