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
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::SeqCst};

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

/// A handle to a queue that is not a set, at every item size there is. In an
/// ISR, eight bytes used to go into a local one pointer wide, over the caller's saved
/// registers on a 32-bit target: run this for one (`--target i686-...`) too.
#[test]
fn selecting_from_what_is_not_a_set_answers_null() {
    let _kernel = boot();
    let item = 0x4141_4141_0001_0007u64;
    for size in 0..=8 {
        let q = xQueueGenericCreate(1, size, 0);
        // SAFETY: eight readable bytes, the widest item there is.
        let sent = unsafe { xQueueGenericSend(q, (&raw const item).cast(), 0, 0) };
        assert_eq!(sent, PD_PASS);
        assert_eq!(xQueueSelectFromSetFromISR(q), null_mut(), "{size} bytes");
        assert_eq!(xQueueSelectFromSet(q, 0), null_mut(), "{size} bytes");
        let mask = u64::MAX.checked_shr(64 - 8 * size as u32).unwrap_or(0);
        assert_eq!(take(q), (PD_PASS, item & mask), "{size} bytes, still there");
        vQueueDelete(q);
    }
    let sem = xQueueCreateCountingSemaphore(1, 1);
    assert_eq!(xQueueSelectFromSetFromISR(sem), null_mut());
    assert_eq!(xQueueSelectFromSet(sem, 0), null_mut());
    assert_eq!(uxQueueMessagesWaiting(sem), 1);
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

/// `xTaskNotifyAndQuery` answers the value being replaced, or zero with a
/// refusal when there is no such task or slot.
#[test]
fn a_notification_answers_the_value_it_replaces() {
    let _kernel = boot();
    let me = xTaskGetCurrentTaskHandle();
    let task_side = |t, slot, value, action| {
        let mut was = 77u32;
        // SAFETY: `was` is writable.
        let ok = unsafe { xTaskGenericNotify(t, slot, value, action, &mut was) };
        (ok, was)
    };
    let isr_side = |t, slot, value, action| {
        let (mut was, mut woken) = (77u32, 0);
        // SAFETY: both are writable.
        let ok = unsafe { xTaskGenericNotifyFromISR(t, slot, value, action, &mut was, &mut woken) };
        (ok, was)
    };
    let nobody = (me as usize + 9) as *mut c_void;
    for (base, notify) in [
        (10, &task_side as &dyn Fn(_, _, _, _) -> _),
        (20, &isr_side),
    ] {
        assert_eq!(
            notify(me, 1, base, 3),
            (PD_PASS, base - 10 + (base == 20) as u32)
        );
        assert_eq!(notify(me, 1, 99, 4), (PD_FAIL, base), "one is pending");
        assert_eq!(notify(me, 1, 0, 2), (PD_PASS, base));
        assert_eq!(notify(me, 1, 0, 0), (PD_PASS, base + 1));
        assert_eq!(notify(me, 3, 0, 0), (PD_FAIL, 0), "no such slot");
        assert_eq!(notify(nobody, 0, 0, 0), (PD_FAIL, 0), "no such task");
        assert_eq!(notify(me, 0, 0, 5), (PD_FAIL, 77), "no such action");
    }
}

unsafe extern "C" fn returns(_: *mut c_void) {}

/// `xTaskCreate` of a task at `priority`, with somewhere to write the handle.
fn create(priority: u32, out: *mut *mut c_void) -> BaseType_t {
    // SAFETY: a NUL-terminated name, and `out` is NULL or writable.
    unsafe {
        xTaskCreate(
            returns,
            c"made".as_ptr(),
            128,
            null_mut(),
            priority as _,
            out,
        )
    }
}

/// A new task that outranks its creator runs before `xTaskCreate` returns, and
/// `tasks.c` has written the handle by then.
#[test]
fn a_new_task_finds_its_own_handle_already_written() {
    static HANDLE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
    static SEEN: AtomicUsize = AtomicUsize::new(0);
    let _kernel = boot();
    HANDLE.store(null_mut(), SeqCst);
    on_switch(|| SEEN.store(HANDLE.load(SeqCst) as usize, SeqCst));
    assert_eq!(create(4, HANDLE.as_ptr()), PD_PASS);
    assert_eq!(SWITCHES.load(SeqCst), 1, "it outranks us");
    let made = HANDLE.load(SeqCst);
    assert!(!made.is_null());
    assert_eq!(SEEN.load(SeqCst), made as usize);
}

/// "A delay time of zero just forces a reschedule" (`tasks.c`).
#[test]
fn a_delay_of_zero_yields() {
    let _kernel = boot();
    vTaskDelay(0);
    assert_ne!(SWITCHES.load(SeqCst), 0);
}

/// `stream_buffer.c` asserts on a NULL buffer; nothing moves for one here.
#[test]
fn a_null_stream_buffer_pointer_moves_nothing() {
    let _kernel = boot();
    for message in [0, 1] {
        let b = xStreamBufferGenericCreate(32, 1, message, null_mut(), null_mut());
        assert!(!b.is_null());
        for n in [0, 4] {
            // SAFETY: NULL is what is being asked about.
            unsafe {
                assert_eq!(xStreamBufferSend(b, null(), n, 5), 0);
                assert_eq!(xStreamBufferSendFromISR(b, null(), n, null_mut()), 0);
            }
        }
        assert_eq!(xStreamBufferBytesAvailable(b), 0);
        let data = [1u8, 2, 3];
        // SAFETY: three readable bytes; then NULL again.
        unsafe {
            assert_eq!(xStreamBufferSend(b, data.as_ptr().cast(), 3, 0), 3);
            for n in [0, 4] {
                assert_eq!(xStreamBufferReceive(b, null_mut(), n, 5), 0);
                assert_eq!(xStreamBufferReceiveFromISR(b, null_mut(), n, null_mut()), 0);
            }
        }
        let mut out = [0u8; 4];
        // SAFETY: four writable bytes.
        let got = unsafe { xStreamBufferReceive(b, out.as_mut_ptr().cast(), 4, 0) };
        assert_eq!((got, out), (3, [1, 2, 3, 0]), "still there");
        vStreamBufferDelete(b);
    }
}

/// The Cortex-M port's `prvTaskExitError` asserts and stops.
#[test]
fn a_task_that_returns_is_reported() {
    let _kernel = boot();
    let mut task = null_mut();
    assert_eq!(create(1, &mut task), PD_PASS);
    let index = (task as usize - 1) & 0xffff;
    // SAFETY: only `arm_task` stores here, and it stores this type.
    let entry: extern "C" fn(usize) -> ! = unsafe { core::mem::transmute(ENTRY.load(SeqCst)) };
    EXPECT_DEATH.store(true, SeqCst);
    std::thread::spawn(move || entry(index));
    for _ in 0..500 {
        if DIED.load(SeqCst) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    EXPECT_DEATH.store(false, SeqCst);
    assert!(DIED.load(SeqCst), "it spun instead");
}

/// `portBYTE_ALIGNMENT`: C stores a `u64` in what `pvPortMalloc` gives it.
#[test]
fn allocated_memory_is_aligned() {
    let _kernel = boot();
    for size in [1, 7, 8, 24, 100] {
        let p = pvPortMalloc(size);
        assert!(!p.is_null());
        assert_eq!(p as usize % 8, 0);
        vPortFree(p);
    }
}
