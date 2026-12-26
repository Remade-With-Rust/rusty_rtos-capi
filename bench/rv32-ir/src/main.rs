#![no_std]
#![no_main]
#![allow(non_snake_case, unused_unsafe)]
//! Exact rv32 instruction rows for the C ABI.
//!
//! Two layers. The `core_*` rows call `rusty_rtos-capi-core` (the pointer-free
//! rules: codec, cstr, retry). The rest call `seam/abi.rs` the way a C program
//! does -- through an opaque `extern "C"` pointer, on the real kernel and the
//! shipped RISC-V port -- so they include the kernel's own work.
//!
//! Every path has a common row and a differently shaped one (`_odd`, `_isr`,
//! `_block`): edge sizes, refusals, NULLs, long names. Every answer and every
//! byte written is folded into the row's anchor.

use panic_halt as _;
use riscv as _;
#[allow(dead_code)]
#[path = "../../../seam/abi.rs"]
mod abi;
mod cell;
mod rig;

pub(crate) use cell::{
    arm_task, die, where_it_runs, with_kernel, without_interrupts, yield_now, CapiConfig, BUFFERS,
    QUEUES, STACK_WORDS, TASKS, TIMERS,
};
use core::ffi::{c_char, c_void};
use core::hint::black_box;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering};
use rig::{fold, pass, row};
use rusty_rtos_capi_core::{codec, cstr, retry};
use rusty_rtos_core::handle::{Handle, Queue, Task};

/// Call a seam function as C does: through a pointer the optimiser cannot see.
macro_rules! c {
    ($f:ident()) => {
        unsafe { opaque::c0(abi::$f)() }
    };
    ($f:ident($a:expr)) => {
        unsafe { opaque::c1(abi::$f)($a) }
    };
    ($f:ident($a:expr, $b:expr)) => {
        unsafe { opaque::c2(abi::$f)($a, $b) }
    };
    ($f:ident($a:expr, $b:expr, $c:expr)) => {
        unsafe { opaque::c3(abi::$f)($a, $b, $c) }
    };
    ($f:ident($a:expr, $b:expr, $c:expr, $d:expr)) => {
        unsafe { opaque::c4(abi::$f)($a, $b, $c, $d) }
    };
    ($f:ident($a:expr, $b:expr, $c:expr, $d:expr, $e:expr)) => {
        unsafe { opaque::c5(abi::$f)($a, $b, $c, $d, $e) }
    };
    ($f:ident($a:expr, $b:expr, $c:expr, $d:expr, $e:expr, $g:expr)) => {
        unsafe { opaque::c6(abi::$f)($a, $b, $c, $d, $e, $g) }
    };
}

/// The pointers: one per arity, because the item's own type fixes the arguments'.
mod opaque {
    use core::hint::black_box;
    pub fn c0<R>(f: unsafe extern "C" fn() -> R) -> unsafe extern "C" fn() -> R {
        black_box(f)
    }
    pub fn c1<A, R>(f: unsafe extern "C" fn(A) -> R) -> unsafe extern "C" fn(A) -> R {
        black_box(f)
    }
    pub fn c2<A, B, R>(f: unsafe extern "C" fn(A, B) -> R) -> unsafe extern "C" fn(A, B) -> R {
        black_box(f)
    }
    pub fn c3<A, B, C, R>(
        f: unsafe extern "C" fn(A, B, C) -> R,
    ) -> unsafe extern "C" fn(A, B, C) -> R {
        black_box(f)
    }
    pub fn c4<A, B, C, D, R>(
        f: unsafe extern "C" fn(A, B, C, D) -> R,
    ) -> unsafe extern "C" fn(A, B, C, D) -> R {
        black_box(f)
    }
    pub fn c5<A, B, C, D, E, R>(
        f: unsafe extern "C" fn(A, B, C, D, E) -> R,
    ) -> unsafe extern "C" fn(A, B, C, D, E) -> R {
        black_box(f)
    }
    pub fn c6<A, B, C, D, E, G, R>(
        f: unsafe extern "C" fn(A, B, C, D, E, G) -> R,
    ) -> unsafe extern "C" fn(A, B, C, D, E, G) -> R {
        black_box(f)
    }
}

const SEED: u64 = 0xcbf2_9ce4_8422_2325;
const BACK: i32 = 0;
const FRONT: i32 = 1;
const OVERWRITE: i32 = 2;

unsafe extern "C" fn c_task(_: *mut c_void) {}

static FIRED: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" fn c_timer(t: *mut c_void) {
    FIRED.fetch_add(t as usize as u32, Ordering::Relaxed);
}

fn s(bytes: &'static [u8]) -> *const c_char {
    black_box(bytes.as_ptr().cast())
}
fn bytes(h: u64, b: &[u8]) -> u64 {
    b.iter().fold(h, |h, &x| fold(h, u64::from(x)))
}
fn cp<T>(v: &T) -> *const c_void {
    core::ptr::from_ref(v).cast()
}
fn mp<T>(v: &mut T) -> *mut c_void {
    core::ptr::from_mut(v).cast()
}

/// Let the timer daemon's half of every posted command happen.
fn drain_timer_commands() {
    with_kernel(|k| {
        while let Ok(rusty_rtos_kernel_core::queue::Wait::Ready(true)) =
            k.process_one_timer_command(0)
        {}
    });
}

fn core_rows() {
    const VALID: [usize; 8] = [
        0x0001_0001,
        0x0001_0002,
        0x0003_0008,
        0x0001_0010,
        0x0007_0001,
        0x0002_0003,
        0x00ff_0004,
        0x0001_0020,
    ];
    const EDGE: [usize; 8] = [
        0,
        1,
        2,
        0xffff,
        0x1_0000,
        0x8000_0000,
        usize::MAX - 1,
        usize::MAX,
    ];
    let handles = |set: &[usize]| {
        let mut h = SEED;
        for _ in 0..8 {
            for &raw in black_box(set) {
                h = fold(
                    h,
                    match codec::handle_from_c::<Task>(black_box(raw)) {
                        Some(t) => codec::handle_to_c(black_box(t)) as u64,
                        None => 7,
                    },
                );
                h = fold(
                    h,
                    codec::handle_from_c::<Queue>(raw)
                        .map_or(9, |q: Handle<Queue>| u64::from(q.index())),
                );
            }
        }
        h
    };
    row("core_handle", || handles(&VALID));
    row("core_handle_odd", || handles(&EDGE));

    let items = |sizes: &[usize]| {
        let src = black_box([0x11u8, 0xa5, 0x5a, 0xff, 1, 2, 3, 4, 5, 6, 7, 8]);
        let mut h = SEED;
        for _ in 0..4 {
            for &n in black_box(sizes) {
                let v = codec::item_from_bytes(&src[..n]);
                let mut out = [0xeeu8; 12];
                let wrote = codec::item_to_bytes(black_box(v), &mut out[..n]);
                h = bytes(fold(fold(h, v), wrote as u64), black_box(&out[..n.max(1)]));
            }
        }
        h
    };
    row("core_item", || items(&[4, 4, 4, 4, 4, 1, 2, 8]));
    row("core_item_odd", || items(&[0, 3, 5, 6, 7, 9, 12, 0]));
    row("core_set_item", || {
        let mut h = SEED;
        for _ in 0..8 {
            for v in black_box([
                0u64,
                1,
                0x1_0001,
                0x7_0010,
                0xffff_ffff,
                u64::MAX,
                u64::MAX - 1,
                0x10_0000_0000,
            ]) {
                h = fold(h, codec::set_item_to_c(black_box(v)));
            }
        }
        h
    });

    let names = |set: &[&[u8]], limit: usize| {
        let mut h = SEED;
        for _ in 0..4 {
            for n in black_box(set) {
                h = bytes(
                    h,
                    cstr::name_from(black_box(n), black_box(limit)).as_bytes(),
                );
                h = fold(h, cstr::strnlen(black_box(n), limit) as u64);
            }
        }
        h
    };
    row("core_name", || {
        names(
            &[
                b"IDLE\0\0\0\0",
                b"Tmr Svc\0",
                b"PollQ\0junk",
                b"QConsB1\0",
                b"MuHigh\0",
            ],
            cstr::MAX_NAME_BYTES,
        )
    });
    row("core_name_odd", || {
        names(
            &[
                b"",
                b"\0",
                b"\xff\xfe\0",
                b"Caf\xc3\xa9 task\0",
                &[b'x'; 40],
                b"no terminator",
            ],
            cstr::MAX_NAME_BYTES,
        )
    });
    row("core_path", || {
        names(
            &[b"F:/coding/oracle/FreeRTOS/Demo/Common/Minimal/QueueSet.c\0"],
            cstr::MAX_PATH_BYTES,
        )
    });
    row("core_retry", || {
        let mut h = SEED;
        for t in 0..16u64 {
            h = fold(
                h,
                matches!(retry::on_blocked(black_box(t & 3)), retry::Blocked::Yield) as u64,
            );
            let mut g = retry::SpinGuard::with_limit(black_box(4));
            while !g.blocked() {}
            h = fold(h, u64::from(black_box(g).spins()));
        }
        h
    });
}

fn queue_rows() {
    let q4 = c!(xQueueGenericCreate(4, 4, 0));
    let q1 = c!(xQueueGenericCreate(1, 4, 0));
    let sized: [*mut c_void; 6] = [0u32, 1, 2, 3, 6, 8].map(|n| c!(xQueueGenericCreate(2, n, 0)));
    row("queue_word", || {
        let mut h = SEED;
        for i in 0..16u32 {
            let (v, mut o) = (black_box(i * 0x0101_0101), 0u32);
            h = fold(h, c!(xQueueGenericSend(q4, cp(&v), 0, BACK)) as u64);
            h = fold(h, c!(uxQueueMessagesWaiting(q4.cast_const())) as u64);
            h = fold(h, c!(xQueueReceive(q4, mp(&mut o), 0)) as u64);
            h = fold(h, u64::from(black_box(o)));
        }
        h
    });
    row("queue_odd", || {
        let mut h = SEED;
        for (i, &q) in black_box(&sized).iter().enumerate() {
            let (v, mut o) = (black_box([i as u8 + 0x81; 8]), [0u8; 8]);
            h = fold(h, c!(xQueueGenericSend(q, cp(&v), 0, FRONT)) as u64);
            h = fold(h, c!(xQueueGenericSend(q, null(), 0, BACK)) as u64);
            h = fold(h, c!(xQueueGenericSend(q, cp(&v), 0, BACK)) as u64); // full
            for _ in 0..3 {
                // the third finds it empty
                h = bytes(
                    fold(h, c!(xQueueReceive(q, mp(&mut o), 0)) as u64),
                    black_box(&o),
                );
            }
        }
        let mut o = 0u32;
        h = fold(h, c!(xQueueReceive(null_mut(), mp(&mut o), 0)) as u64);
        h = fold(h, c!(xQueueGenericSend(q4, cp(&o), 0, 9)) as u64); // no such position
        fold(
            h,
            c!(xQueueReceive(
                0xdead_0009usize as *mut c_void,
                mp(&mut o),
                0
            )) as u64,
        )
    });
    row("queue_overwrite_peek", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let (v, mut o) = (black_box(i * 77), 0u32);
            h = fold(h, c!(xQueueGenericSend(q1, cp(&v), 0, OVERWRITE)) as u64);
            h = fold(h, c!(xQueuePeek(q1, mp(&mut o), 0)) as u64);
            h = fold(h, u64::from(black_box(o)));
            h = fold(h, c!(uxQueueSpacesAvailable(q1.cast_const())) as u64);
        }
        fold(h, c!(xQueueGenericReset(q1, 0)) as u64)
    });
    row("queue_isr", || {
        let mut h = SEED;
        for i in 0..16u32 {
            let (v, mut o, mut w) = (black_box(i * 0x0003_0101), 0u32, 0i32);
            h = fold(
                h,
                c!(xQueueGenericSendFromISR(q4, cp(&v), &mut w, BACK)) as u64,
            );
            h = fold(h, c!(xQueuePeekFromISR(q4, mp(&mut o))) as u64);
            h = fold(
                h,
                c!(xQueueReceiveFromISR(q4, mp(&mut o), null_mut())) as u64,
            );
            h = fold(h, u64::from(black_box(o)) + black_box(w) as u64);
        }
        h
    });
    row("queue_block", || {
        cell::RESUME.store(true, Ordering::Relaxed);
        let (mut h, mut o) = (SEED, 0u32);
        for t in 1..4u32 {
            h = fold(h, c!(xQueueReceive(q4, mp(&mut o), t)) as u64);
            h = fold(h, c!(xQueuePeek(q4, mp(&mut o), t)) as u64);
        }
        cell::RESUME.store(false, Ordering::Relaxed);
        h
    });

    let set = c!(xQueueCreateSet(8));
    let (ma, mb) = (
        c!(xQueueGenericCreate(2, 4, 0)),
        c!(xQueueCreateCountingSemaphore(2, 0)),
    );
    row("set_admin", || {
        let mut h = SEED;
        for _ in 0..4 {
            h = fold(h, c!(xQueueAddToSet(ma, set)) as u64);
            h = fold(h, c!(xQueueAddToSet(mb, set)) as u64);
            h = fold(h, c!(xQueueAddToSet(ma, set)) as u64); // already in one
            h = fold(h, c!(xQueueRemoveFromSet(mb, set)) as u64);
            h = fold(h, c!(xQueueRemoveFromSet(ma, set)) as u64);
        }
        fold(h, c!(xQueueAddToSet(null_mut(), set)) as u64)
    });
    let _ = c!(xQueueAddToSet(ma, set));
    let _ = c!(xQueueAddToSet(mb, set));
    row("set_select", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let (v, mut o) = (black_box(i), 0u32);
            h = fold(h, c!(xQueueGenericSend(ma, cp(&v), 0, BACK)) as u64);
            h = fold(h, c!(xQueueSelectFromSet(set, 0)) as u64);
            h = fold(
                h,
                c!(xQueueReceive(ma, mp(&mut o), 0)) as u64 + u64::from(black_box(o)),
            );
            h = fold(h, c!(xQueueGiveFromISR(mb, null_mut())) as u64);
            h = fold(h, c!(xQueueSelectFromSetFromISR(set)) as u64);
            h = fold(h, c!(xQueueSemaphoreTake(mb, 0)) as u64);
            h = fold(h, c!(xQueueSelectFromSet(set, 0)) as u64); // empty
        }
        h
    });
    row("set_read", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let (v, mut o) = (black_box(i), 0usize);
            h = fold(h, c!(xQueueGenericSend(ma, cp(&v), 0, BACK)) as u64);
            h = fold(
                h,
                c!(xQueuePeek(set, mp(&mut o), 0)) as u64 + black_box(o) as u64,
            );
            o = 0;
            h = fold(
                h,
                c!(xQueuePeekFromISR(set, mp(&mut o))) as u64 + black_box(o) as u64,
            );
            o = 0;
            h = fold(
                h,
                c!(xQueueReceive(set, mp(&mut o), 0)) as u64 + black_box(o) as u64,
            );
            h = fold(h, c!(xQueueReceive(ma, mp(&mut o), 0)) as u64);
        }
        h
    });

    let (m, rm) = (c!(xQueueCreateMutex(1)), c!(xQueueCreateMutex(4)));
    row("semaphore", || {
        let mut h = SEED;
        for _ in 0..8 {
            h = fold(h, c!(xQueueSemaphoreTake(m, 0)) as u64);
            h = fold(h, c!(xQueueGetMutexHolder(m)) as u64);
            h = fold(h, c!(xQueueGenericSend(m, null(), 0, BACK)) as u64);
            h = fold(h, c!(xQueueGetMutexHolderFromISR(m)) as u64); // NULL
            h = fold(h, c!(xQueueTakeMutexRecursive(rm, 0)) as u64);
            h = fold(h, c!(xQueueGiveMutexRecursive(rm)) as u64);
        }
        h
    });
    row("queue_create", || {
        let mut h = SEED;
        for i in 0..4u32 {
            let q = c!(xQueueGenericCreate(4, i * 2, 0));
            let t = c!(xQueueCreateCountingSemaphore(3, 1));
            h = fold(fold(h, q as u64), t as u64);
            c!(vQueueDelete(q));
            c!(vQueueDelete(t));
        }
        fold(h, c!(xQueueGenericCreate(4, 9, 0)) as u64) // refused
    });

    // Handles that are not a set's, last because it makes one more. It is
    // also the 32-bit test that a wrong handle writes over nothing.
    let not_sets: [*mut c_void; 6] = [
        sized[5],
        q4,
        sized[2],
        sized[0],
        c!(xQueueCreateCountingSemaphore(2, 1)),
        null_mut(),
    ];
    row("set_wrong_kind", || {
        let mut h = SEED;
        for &q in black_box(&not_sets) {
            let (v, mut o) = (black_box(0x4141_4141_0001_0007u64), 0u64);
            h = fold(h, c!(xQueueGenericSend(q, cp(&v), 0, BACK)) as u64);
            for from_isr in [true, false] {
                let member = if from_isr {
                    c!(xQueueSelectFromSetFromISR(q))
                } else {
                    c!(xQueueSelectFromSet(q, 0))
                };
                assert!(member.is_null());
                h = fold(h, member as u64);
            }
            h = fold(h, c!(xQueueReceive(q, mp(&mut o), 0)) as u64);
            h = fold(h, black_box(o));
        }
        h
    });
}

fn task_rows() {
    let me = c!(xTaskGetCurrentTaskHandle());
    let make = |names: &[*const c_char]| {
        let mut h = SEED;
        for &n in names {
            let mut t: *mut c_void = null_mut();
            h = fold(
                h,
                c!(xTaskCreate(
                    c_task,
                    n,
                    128,
                    5usize as *mut c_void,
                    1,
                    &mut t
                )) as u64,
            );
            h = fold(h, black_box(t) as u64);
            h = fold(h, c!(xTaskGetHandle(n)) as u64);
            c!(vTaskDelete(t));
            with_kernel(|k| k.check_tasks_waiting_termination());
        }
        h
    };
    let short = [
        s(b"IDLE2\0"),
        s(b"PolSEM1\0"),
        s(b"QConsB1\0"),
        s(b"MuHigh\0"),
    ];
    let odd = [
        s(b"\0"),
        null(),
        s(b"a_name_far_longer_than_the_thirty_two_byte_ceiling\0"),
        s(b"Caf\xc3\xa9\0"),
        s(b"\xff\xfe\0"),
    ];
    row("task_create", || make(&short));
    row("task_create_odd", || make(&odd));
    let mut other: *mut c_void = null_mut();
    let _ = c!(xTaskCreate(
        c_task,
        s(b"other\0"),
        128,
        null_mut(),
        1,
        &mut other
    ));
    row("task_query", || {
        let mut h = SEED;
        for _ in 0..8 {
            h = fold(h, c!(xTaskGetTickCount()) as u64);
            h = fold(h, c!(xTaskGetCurrentTaskHandle()) as u64);
            h = fold(h, c!(uxTaskPriorityGet(null())) as u64);
            h = fold(h, c!(uxTaskPriorityGet(other.cast_const())) as u64);
            h = fold(h, c!(eTaskGetState(other)) as u64);
            h = fold(h, c!(uxTaskGetNumberOfTasks()) as u64);
        }
        fold(h, c!(eTaskGetState(null_mut())) as u64)
    });
    row("task_control", || {
        let mut h = SEED;
        for i in 0..8u32 {
            c!(vTaskPrioritySet(other, 1 + (i & 1)));
            c!(vTaskSuspend(other));
            h = fold(h, c!(eTaskGetState(other)) as u64);
            c!(vTaskResume(other));
            c!(vTaskSuspendAll());
            h = fold(h, c!(xTaskResumeAll()) as u64);
            c!(vPortEnterCritical());
            c!(vPortExitCritical());
        }
        fold(h, c!(xTaskAbortDelay(other)) as u64)
    });
    row("task_delay", || {
        cell::RESUME.store(true, Ordering::Relaxed);
        let mut h = SEED;
        let mut last: u32 = c!(xTaskGetTickCount());
        for t in 1..5u32 {
            c!(vTaskDelay(t));
            h = fold(
                h,
                c!(xTaskDelayUntil(&mut last, 8)) as u64 + u64::from(black_box(last)),
            );
            h = fold(h, c!(xTaskGetTickCountFromISR()) as u64);
        }
        cell::RESUME.store(false, Ordering::Relaxed);
        h
    });

    row("notify", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let mut v = 0u32;
            h = fold(h, c!(xTaskGenericNotify(me, 0, i, 1, null_mut())) as u64);
            h = fold(
                h,
                c!(xTaskGenericNotifyWait(0, 0, u32::MAX, &mut v, 5)) as u64
                    + u64::from(black_box(v)),
            );
            h = fold(h, c!(xTaskGenericNotify(me, 0, 0, 2, null_mut())) as u64);
            h = fold(h, c!(ulTaskGenericNotifyTake(0, 1, 5)) as u64);
        }
        h
    });
    row("notify_odd", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let mut v = 0u32;
            for action in [3, 4, 0, 5] {
                // xTaskNotifyAndQuery; NoOverwrite is refused, 5 is no action
                h = fold(
                    h,
                    c!(xTaskGenericNotify(me, 1, i, action, &mut v)) as u64
                        + u64::from(black_box(v)),
                );
            }
            h = fold(h, c!(ulTaskGenericNotifyValueClear(me, 1, 1)) as u64);
            h = fold(h, c!(xTaskGenericNotifyStateClear(null_mut(), 1)) as u64);
            h = fold(h, c!(xTaskGenericNotifyWait(1, 0, 0, null_mut(), 0)) as u64); // nothing
            h = fold(h, c!(ulTaskGenericNotifyTake(9, 1, 0)) as u64); // no such slot
        }
        fold(
            h,
            c!(xTaskGenericNotify(null_mut(), 0, 0, 0, null_mut())) as u64,
        )
    });
    row("notify_isr", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let (mut v, mut w) = (0u32, 0i32);
            h = fold(
                h,
                c!(xTaskGenericNotifyFromISR(me, 0, i, 3, &mut v, &mut w)) as u64
                    + u64::from(black_box(v)),
            );
            h = fold(
                h,
                c!(xTaskGenericNotifyFromISR(
                    me,
                    0,
                    i,
                    1,
                    null_mut(),
                    null_mut()
                )) as u64,
            );
            c!(vTaskGenericNotifyGiveFromISR(me, 0, &mut w));
            h = fold(
                h,
                c!(ulTaskGenericNotifyTake(0, 1, 0)) as u64 + black_box(w) as u64,
            );
        }
        h
    });
    row("notify_block", || {
        cell::RESUME.store(true, Ordering::Relaxed);
        let mut h = SEED;
        for t in 1..4u32 {
            h = fold(h, c!(xTaskGenericNotifyWait(0, 0, 0, null_mut(), t)) as u64);
            h = fold(h, c!(ulTaskGenericNotifyTake(0, 1, t)) as u64);
        }
        cell::RESUME.store(false, Ordering::Relaxed);
        h
    });
}

fn timer_rows() {
    let cb = c_timer as unsafe extern "C" fn(*mut c_void) as *mut c_void;
    let make = |names: &[*const c_char]| {
        let mut h = SEED;
        for &n in names {
            let t = c!(xTimerCreate(n, 10, 0, 3usize as *mut c_void, cb));
            h = fold(h, t as u64);
            let name: *const c_char = c!(pcTimerGetName(t));
            h = fold(h, c!(strlen(name)) as u64);
            // SAFETY: the seam's own 17-byte buffer; every byte is initialised.
            h = bytes(h, unsafe {
                core::slice::from_raw_parts(name.cast::<u8>(), 17)
            });
            h = fold(
                h,
                c!(xTimerGenericCommandFromTask(t, 5, 0, null_mut(), 0)) as u64,
            );
            drain_timer_commands();
        }
        h
    };
    let short = [
        s(b"T1\0"),
        s(b"FR Timer\0"),
        s(b"AR Timer\0"),
        s(b"Flash\0"),
    ];
    let odd = [
        s(b"\0"),
        null(),
        s(b"exactly_sixteen_\0"),
        s(b"a_timer_name_longer_than_the_array\0"),
        s(b"Caf\xc3\xa9\0"),
    ];
    row("timer_create", || make(&short));
    row("timer_create_odd", || make(&odd));
    let t = c!(xTimerCreate(s(b"tmr\0"), 10, 1, 7usize as *mut c_void, cb));
    row("timer_command", || {
        let mut h = SEED;
        for i in 0..4u32 {
            for cmd in [1, 2, 4, 3] {
                h = fold(
                    h,
                    c!(xTimerGenericCommandFromTask(t, cmd, 10 + i, null_mut(), 0)) as u64,
                );
            }
            drain_timer_commands();
        }
        h
    });
    row("timer_command_isr", || {
        let mut h = SEED;
        for i in 0..4u32 {
            for cmd in [6, 7, 9, 8, 0] {
                let mut w = 0i32;
                h = fold(
                    h,
                    c!(xTimerGenericCommandFromISR(t, cmd, 10 + i, &mut w, 0)) as u64
                        + black_box(w) as u64,
                );
            }
            drain_timer_commands();
        }
        fold(
            h,
            c!(xTimerGenericCommandFromISR(null_mut(), 6, 0, null_mut(), 0)) as u64,
        )
    });
    row("timer_query", || {
        let mut h = SEED;
        for i in 0..8usize {
            h = fold(h, c!(xTimerIsTimerActive(t)) as u64);
            h = fold(h, c!(pvTimerGetTimerID(t.cast_const())) as u64);
            c!(vTimerSetTimerID(t, i as *mut c_void));
            h = fold(h, c!(uxTimerGetReloadMode(t)) as u64);
            c!(vTimerSetReloadMode(t, (i & 1) as i32));
            h = fold(h, c!(strcmp(c!(pcTimerGetName(t)), s(b"tmr\0"))) as u64);
        }
        fold(h, c!(pvTimerGetTimerID(null())) as u64)
    });
    row("timer_expiry", || {
        let handle = codec::handle_from_c(t as usize).unwrap_or_default();
        for burst in [1u32, 1, 1, 5, 70] {
            for _ in 0..burst {
                black_box(abi::note_timer_expiry as fn(_))(handle);
            }
            black_box(abi::drain_timer_expiries as fn())();
        }
        fold(
            u64::from(FIRED.load(Ordering::Relaxed)),
            u64::from(abi::EXPIRIES_LOST.load(Ordering::Relaxed)),
        )
    });
}

fn other_rows() {
    let g = c!(xEventGroupCreate());
    row("event_group", || {
        let mut h = SEED;
        for i in 0..8u32 {
            let mut w = 0i32;
            h = fold(h, c!(xEventGroupSetBits(g, 1 << i)) as u64);
            h = fold(h, c!(xEventGroupGetBitsFromISR(g)) as u64);
            h = fold(h, c!(xEventGroupWaitBits(g, 1 << i, 1, 0, 0)) as u64);
            h = fold(h, c!(xEventGroupClearBits(g, 0xff)) as u64);
            h = fold(h, c!(xEventGroupSync(g, 3, 3, 0)) as u64);
            h = fold(h, c!(xEventGroupSetBitsFromISR(g, 1, &mut w)) as u64);
            drain_timer_commands();
        }
        fold(h, c!(xEventGroupWaitBits(g, 0x800, 0, 1, 0)) as u64)
    });

    let sb = c!(xStreamBufferGenericCreate(64, 1, 0, null_mut(), null_mut()));
    let mb = c!(xStreamBufferGenericCreate(64, 0, 1, null_mut(), null_mut()));
    let data: [u8; 48] = black_box(core::array::from_fn(|i| (i * 7) as u8));
    let mut out = [0u8; 48];
    let mut stream = |b: *mut c_void, sizes: &[usize], isr: bool| {
        let mut h = SEED;
        for _ in 0..4 {
            for &n in sizes {
                let (sent, got): (usize, usize) = if isr {
                    let mut w = 0i32;
                    (
                        c!(xStreamBufferSendFromISR(b, data.as_ptr().cast(), n, &mut w)),
                        c!(xStreamBufferReceiveFromISR(
                            b,
                            out.as_mut_ptr().cast(),
                            48,
                            null_mut()
                        )),
                    )
                } else {
                    (
                        c!(xStreamBufferSend(b, data.as_ptr().cast(), n, 0)),
                        c!(xStreamBufferReceive(b, out.as_mut_ptr().cast(), 48, 3)),
                    )
                };
                h = fold(fold(h, sent as u64), got as u64);
                h = fold(h, u64::from(out[got.saturating_sub(1)]));
            }
        }
        h
    };
    row("stream", || stream(sb, &[4, 1, 8, 4], false));
    row("stream_isr_long", || stream(sb, &[48, 33], true));
    row("message", || stream(mb, &[4, 12, 30], false));
    row("stream_query", || {
        let mut h = SEED;
        for b in [sb, mb, null_mut()] {
            h = fold(h, c!(xStreamBufferBytesAvailable(b)) as u64);
            h = fold(h, c!(xStreamBufferSpacesAvailable(b)) as u64);
            h = fold(h, c!(xStreamBufferIsEmpty(b)) as u64);
            h = fold(h, c!(xStreamBufferIsFull(b)) as u64);
            h = fold(h, c!(xStreamBufferNextMessageLengthBytes(b)) as u64);
            h = fold(h, c!(xStreamBufferReset(b)) as u64);
        }
        h
    });

    row("heap", || {
        let mut h = SEED;
        for n in black_box([16usize, 100, 7, 1024, 0, 100_000]) {
            let p = c!(pvPortMalloc(n));
            h = fold(h, (!p.is_null()) as u64);
            let q = c!(pvPortMalloc(n));
            h = fold(h, (q as usize).wrapping_sub(p as usize) as u64);
            h = fold(h, c!(xPortGetFreeHeapSize()) as u64);
            c!(vPortFree(p));
            c!(vPortFree(q));
        }
        fold(h, c!(xPortGetFreeHeapSize()) as u64)
    });

    let pairs = |set: &[(*const c_char, *const c_char)]| {
        let mut h = SEED;
        for &(a, b) in set {
            h = fold(h, c!(strcmp(a, b)) as u64);
            h = fold(h, c!(strncmp(a, b, 6usize)) as u64);
            h = fold(h, c!(strncmp(a, b, 64usize)) as u64);
            h = fold(h, c!(strlen(a)) as u64);
        }
        h
    };
    let same = [
        (s(b"FR Timer\0"), s(b"FR Timer\0_")),
        (s(b"QConsNB\0"), s(b"QConsNB\0_")),
        (s(b"IDLE\0"), s(b"IDLE\0_")),
    ];
    let odd = [
        (s(b"\0"), s(b"\0_")),
        (s(b"a\0"), s(b"\xff\0")),
        (s(b"QProdB2\0"), s(b"QProdB3\0")),
        (s(b"abc\0"), s(b"abcdef\0")),
        (
            s(b"a_much_longer_string_than_any_task_name_ever_is\0"),
            s(b"a_much_longer_string_than_any_task_name_ever_is\0_"),
        ),
    ];
    row("libc_string", || pairs(&same));
    row("libc_string_odd", || pairs(&odd));
    row("libc_sprintf", || {
        let (mut h, mut buf) = (SEED, [0 as c_char; 24]);
        for (f, v) in [
            (s(b"%d\0"), 0u32),
            (s(b"%d\0"), 1234),
            (s(b"%lu\0"), u32::MAX),
            (s(b"%d\0"), i32::MIN as u32),
            (s(b"n=%u;\0"), 77),
            (s(b"%x\0"), 1),
        ] {
            h = fold(h, c!(sprintf(buf.as_mut_ptr(), f, v)) as u64);
            h = buf.iter().fold(h, |h, &b| fold(h, b as u64));
        }
        h
    });
}

#[riscv_rt::entry]
fn main() -> ! {
    // Self-check rows: the second does exactly twice the first's work.
    let spin = |n: u64| (0..n).fold(SEED, |h, i| fold(h, black_box(i)));
    row("selfcheck_x1", || spin(100));
    row("selfcheck_x2", || spin(200));
    core_rows();
    cell::boot();
    queue_rows();
    task_rows();
    timer_rows();
    other_rows();
    pass()
}
