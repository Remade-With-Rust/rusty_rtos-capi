#![cfg(test)]
//! `seam/abi.rs`, called as C calls it, with the answers checked.
//!
//! The port here switches nothing: it counts critical sections, and when the
//! outermost one ends with a switch pending it runs [`ON_SWITCH`] -- the
//! moment another task would run on a real port.

#[allow(dead_code)]
#[path = "../../../seam/abi.rs"]
mod abi;
mod cell;
pub(crate) use cell::*;

use abi::*;
use core::ffi::c_void;
use core::ptr::null_mut;

fn put(q: *mut c_void, value: u32) -> BaseType_t {
    // SAFETY: a four-byte item, read by a queue made for four bytes.
    unsafe { xQueueGenericSend(q, (&raw const value).cast(), 0, 0) }
}

fn take(q: *mut c_void) -> (BaseType_t, u64) {
    let mut out = 0u64;
    // SAFETY: eight writable bytes, the widest item there is.
    let ok = unsafe { xQueueReceive(q, (&raw mut out).cast(), 0) };
    (ok, out)
}

#[test]
fn an_item_and_a_set_member_come_back_as_they_went_in() {
    let _kernel = boot();
    let q = xQueueGenericCreate(2, 4, 0);
    assert_eq!(put(q, 0xA5A5_0001), PD_PASS);
    assert_eq!(take(q), (PD_PASS, 0xA5A5_0001));
    assert_eq!(take(q), (PD_FAIL, 0));

    let set = xQueueCreateSet(4);
    assert_eq!(xQueueAddToSet(q, set), PD_PASS);
    assert_eq!(put(q, 7), PD_PASS);
    let mut member: *mut c_void = null_mut();
    // SAFETY: a set's item is one handle.
    assert_eq!(
        unsafe { xQueuePeek(set, (&raw mut member).cast(), 0) },
        PD_PASS
    );
    assert_eq!(member, q);
    assert_eq!(xQueueSelectFromSet(set, 0), q);
    assert_eq!(take(q), (PD_PASS, 7));

    assert_eq!(xQueueSelectFromSetFromISR(set), null_mut(), "nothing yet");
    assert_eq!(put(q, 8), PD_PASS);
    assert_eq!(xQueueSelectFromSetFromISR(set), q);
    assert_eq!(xQueueSelectFromSetFromISR(set), null_mut());
    assert_eq!(xQueueSelectFromSetFromISR(null_mut()), null_mut());
}

/// A deleted set's slot is reused, and what replaces it is not a set.
#[test]
fn a_queue_in_a_deleted_set_s_slot_is_an_ordinary_queue() {
    let _kernel = boot();
    let set = xQueueCreateSet(4);
    vQueueDelete(set);
    let q = xQueueGenericCreate(2, 4, 0);
    assert_eq!(set as usize & 0xffff, q as usize & 0xffff, "slot reused");
    assert_eq!(put(q, 41), PD_PASS);
    assert_eq!(take(q), (PD_PASS, 41), "an item is not a handle");
}

/// A semaphore has no item, whatever its slot held before.
#[test]
fn a_semaphore_in_a_reused_slot_writes_no_item() {
    let _kernel = boot();
    for make in [
        (|| xQueueCreateCountingSemaphore(2, 1)) as fn() -> *mut c_void,
        || xQueueCreateMutex(1),
        || xQueueCreateMutex(4),
    ] {
        for was_set in [false, true] {
            let used = if was_set {
                xQueueCreateSet(2)
            } else {
                xQueueGenericCreate(2, 8, 0)
            };
            vQueueDelete(used);
            let sem = make();
            assert_eq!(used as usize & 0xffff, sem as usize & 0xffff);
            let mut out = 0x5555_5555_5555_5555u64;
            // SAFETY: eight writable bytes.
            let ok = unsafe { xQueuePeek(sem, (&raw mut out).cast(), 0) };
            assert_eq!((ok, out), (PD_PASS, 0x5555_5555_5555_5555));
            vQueueDelete(sem);
        }
    }
}
