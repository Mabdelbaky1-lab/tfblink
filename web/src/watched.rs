//! The allocator of the standard library. It only remembers when the browser refuses more memory.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::Ordering;

struct Watched;
fn note(p: *mut u8) -> *mut u8 {
    if p.is_null() {
        crate::exports::FULL.store(true, Ordering::Relaxed);
    }
    p
}
// SAFETY: every call goes on to the allocator of the standard library unchanged.
unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note(System.alloc(l))
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note(System.alloc_zeroed(l))
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note(System.realloc(p, l, n))
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}
#[global_allocator]
static HEAP: Watched = Watched;
