//! What the browser worker can call. Bytes and one text (JSON) go in, one text comes out.
use alloc::{string::String, vec::Vec};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};
use tfblink_core::api::Session;

/// Did the browser refuse more memory? Then the page can say so, instead of "something went wrong".
pub static FULL: AtomicBool = AtomicBool::new(false);

/// What stays in memory between two calls: the session, what the page wrote, the last answer.
struct Room(UnsafeCell<Option<(Session, Vec<u8>, String)>>);
unsafe impl Sync for Room {}
static ROOM: Room = Room(UnsafeCell::new(None));
#[allow(clippy::mut_from_ref)]
fn here() -> &'static mut (Session, Vec<u8>, String) {
    // SAFETY: a worker is one thread, and no exported function calls another one that keeps this borrowed.
    unsafe { &mut *ROOM.0.get() }.get_or_insert_with(Default::default)
}

/// Room for `bytes` bytes. The page writes there what the next call takes.
#[no_mangle]
pub extern "C" fn room(bytes: u32) -> *mut u8 {
    let h = here();
    h.1 = alloc::vec![0; bytes as usize];
    h.1.as_mut_ptr()
}
/// The room holds the lists (also packed with gzip). 1: taken.
#[no_mangle]
pub extern "C" fn take_lists() -> u32 {
    let h = here();
    let b = core::mem::take(&mut h.1);
    h.0.set_lists(&b).is_ok() as u32
}
/// The room holds replacements.json or hints.json. 1: taken.
#[no_mangle]
pub extern "C" fn take_facts() -> u32 {
    let h = here();
    let b = core::mem::take(&mut h.1);
    h.0.add_facts(&b).is_ok() as u32
}
/// The room holds the path of a file (`path_bytes` long) and behind it the file. 1: taken, 0: not a file that we read.
#[no_mangle]
pub extern "C" fn take_file(path_bytes: u32) -> u32 {
    let h = here();
    let mut b = core::mem::take(&mut h.1);
    let text = b.split_off((path_bytes as usize).min(b.len()));
    h.0.add_file(&String::from_utf8_lossy(&b), text) as u32
}
/// The room holds a .zip. The number of files that were taken; -1: this is not a .zip.
#[no_mangle]
pub extern "C" fn take_zip() -> i32 {
    let h = here();
    let b = core::mem::take(&mut h.1);
    h.0.add_zip(&b).map_or(-1, |n| n as i32)
}
/// The room holds the path of a file that the page could not hand over. `why`: 0 too large, 1 cannot be opened, 2 a link that was not
/// followed, 3 too many files. The answers name it.
#[no_mangle]
pub extern "C" fn not_read(why: u32) {
    let h = here();
    let b = core::mem::take(&mut h.1);
    h.0.not_read(&String::from_utf8_lossy(&b), ["large", "closed", "link", "many"][why.min(3) as usize]);
}
/// Forgets all files. Lists and facts stay.
#[no_mangle]
pub extern "C" fn forget() {
    let h = here();
    h.0.clear();
    (h.1, h.2) = (Vec::new(), String::new());
}
/// The room holds a question. The length of the answer in bytes.
#[no_mangle]
pub extern "C" fn ask() -> u32 {
    let h = here();
    let q = core::mem::take(&mut h.1);
    h.2 = h.0.ask(core::str::from_utf8(&q).unwrap_or(""));
    h.2.len() as u32
}
/// Where the answer stands (UTF-8).
#[no_mangle]
pub extern "C" fn answer() -> *const u8 {
    here().2.as_ptr()
}
/// After a stop in the middle: 1 when the browser had no more memory to give.
#[no_mangle]
pub extern "C" fn memory_is_full() -> u32 {
    FULL.load(Ordering::Relaxed) as u32
}
