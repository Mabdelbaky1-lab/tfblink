//! For a compiler without a web target: memory in classes of powers of two, and what happens at a panic. The product takes both from the standard library.
use core::{
    alloc::{GlobalAlloc, Layout},
    cell::UnsafeCell,
    ptr::null_mut,
};

extern "C" {
    fn fg_grow(pages: usize) -> usize;
    fn fg_trap() -> !;
}

struct Heap(UnsafeCell<([*mut u8; 48], usize, usize)>);
unsafe impl Sync for Heap {}
fn class(l: Layout) -> usize {
    l.size().max(l.align()).max(16).next_power_of_two().trailing_zeros() as usize
}
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let h = &mut *self.0.get();
        let k = class(l);
        if k >= 48 {
            return null_mut();
        }
        let p = h.0[k];
        if !p.is_null() {
            h.0[k] = *(p as *mut *mut u8);
            return p;
        }
        let n = 1usize << k;
        let at = (h.1 + n - 1) & !(n.min(65536) - 1);
        if at + n > h.2 {
            let pages = ((at + n - h.2 + 65535) / 65536).max(16);
            let old = fg_grow(pages);
            if old == usize::MAX {
                crate::exports::FULL.store(true, core::sync::atomic::Ordering::Relaxed);
                return null_mut();
            }
            if h.2 == 0 {
                h.1 = old * 65536;
                h.2 = (old + pages) * 65536;
                return self.alloc(l);
            }
            h.2 += pages * 65536;
        }
        h.1 = at + n;
        at as *mut u8
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let h = &mut *self.0.get();
        let k = class(l);
        *(p as *mut *mut u8) = h.0[k];
        h.0[k] = p;
    }
}
#[global_allocator]
static HEAP: Heap = Heap(UnsafeCell::new(([null_mut(); 48], 0, 0)));
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { fg_trap() }
}
