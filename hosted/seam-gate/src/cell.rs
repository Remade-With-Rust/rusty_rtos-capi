//! What `seam/abi.rs` asks a cell for, with nothing running.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusty_rtos_core::config::Config;
use rusty_rtos_core::handle::TaskHandle;
use rusty_rtos_core::isr::Woken;
use rusty_rtos_core::port::Port;
use rusty_rtos_core::tick::Bits32;
use rusty_rtos_core::trace::{Event, Trace};
use rusty_rtos_kernel_core::{list_slots_for, lists_for, Kernel};

#[derive(Debug, Clone, Copy, Default)]
pub struct CapiConfig;

impl Config for CapiConfig {
    type Tick = Bits32;
    const TICK_RATE_HZ: u32 = 1000;
    const MAX_PRIORITIES: u8 = 5;
    const MINIMAL_STACK_SIZE: usize = 256;
    const MAX_TASK_NAME_LEN: usize = 16;
    const TIMER_TASK_PRIORITY: u8 = 2;
    const TIMER_TASK_STACK_DEPTH: usize = 256;
    const TIMER_QUEUE_LENGTH: usize = 10;
    const NOTIFICATION_ARRAY_ENTRIES: usize = 3;
    const MESSAGE_LENGTH_BYTES: usize = rusty_rtos_capi_core::ctypes::MESSAGE_LENGTH_BYTES;
}

#[derive(Debug, Default)]
pub struct NoTrace;
impl Trace for NoTrace {
    const WANTS_NAMES: bool = false;
    fn event(&mut self, _tick: u64, _event: Event<'_>) {}
}

static NESTING: AtomicU32 = AtomicU32::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
/// Switches taken since [`boot`].
pub static SWITCHES: AtomicU32 = AtomicU32::new(0);
/// A `fn()` to run where the pended switch is taken, or zero.
pub static ON_SWITCH: AtomicUsize = AtomicUsize::new(0);

fn enter() {
    NESTING.fetch_add(1, SeqCst);
}

fn exit() {
    if NESTING.fetch_sub(1, SeqCst) == 1 {
        take_switch();
    }
}

fn take_switch() {
    if NESTING.load(SeqCst) == 0 && PENDING.swap(false, SeqCst) {
        SWITCHES.fetch_add(1, SeqCst);
        let hook = ON_SWITCH.swap(0, SeqCst);
        if hook != 0 {
            // SAFETY: only `on_switch` stores here, and it stores a `fn()`.
            let hook: fn() = unsafe { core::mem::transmute(hook) };
            hook();
        }
    }
}

/// Run `hook` at the next switch.
pub fn on_switch(hook: fn()) {
    ON_SWITCH.store(hook as usize, SeqCst);
}

#[derive(Debug, Default)]
pub struct CountingPort;

impl Port for CountingPort {
    const COMMITS_SWITCH: bool = true;
    fn yield_now(&self) {
        yield_now();
    }
    fn yield_from_isr(&self, woken: Woken) {
        if woken.needed() {
            yield_now();
        }
    }
    fn enter_critical(&self) {
        enter();
    }
    fn exit_critical(&self) {
        exit();
    }
    fn set_interrupt_mask_from_isr(&self) -> u32 {
        enter();
        0
    }
    fn clear_interrupt_mask_from_isr(&self, _saved: u32) {
        exit();
    }
    fn in_isr(&self) -> bool {
        false
    }
}

pub const TASKS: usize = 16;
pub const QUEUES: usize = 16;
pub const TIMERS: usize = 8;
pub const BUFFERS: usize = 4;
pub const STACK_WORDS: usize = 512;
const GROUPS: usize = 4;

#[derive(Debug, Clone, Copy, Default)]
pub struct CapiTickHook;

impl rusty_rtos_core::hooks::TickHook<K> for CapiTickHook {
    fn tick(self, _kernel: &mut K) -> Self {
        self
    }
    fn timer(_: &mut K, timer: rusty_rtos_core::handle::TimerHandle, _callback: u16, _id: u64) {
        crate::abi::note_timer_expiry(timer);
    }
    fn pended(kernel: &mut K, function: u16, param1: u64, param2: u64) {
        let _ = kernel.event_group_pended_call(function, param1, param2);
    }
}

pub type K = Kernel<
    CapiConfig,
    CountingPort,
    NoTrace,
    CapiTickHook,
    TASKS,
    {
        list_slots_for(
            TASKS,
            TIMERS,
            lists_for(CapiConfig::MAX_PRIORITIES, QUEUES, GROUPS),
        )
    },
    { lists_for(CapiConfig::MAX_PRIORITIES, QUEUES, GROUPS) },
    QUEUES,
    128,
    BUFFERS,
    1024,
    TIMERS,
    GROUPS,
    { <CapiConfig as Config>::TIMER_QUEUE_LENGTH },
>;

struct KernelCell(UnsafeCell<Option<K>>);
// SAFETY: every test holds `boot`'s guard for as long as it runs.
unsafe impl Sync for KernelCell {}
static KERNEL: KernelCell = KernelCell(UnsafeCell::new(None));
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A new kernel with one running task, `caller`, at priority 3. The kernel is
/// a static, so a test holds the guard to its end.
pub fn boot() -> MutexGuard<'static, ()> {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    NESTING.store(0, SeqCst);
    PENDING.store(false, SeqCst);
    ON_SWITCH.store(0, SeqCst);
    // SAFETY: the guard is held, so no other test is using the kernel.
    unsafe { *KERNEL.0.get() = Some(K::new(CountingPort, NoTrace).unwrap()) };
    with_kernel(|k| {
        k.create_task("caller", 3).unwrap();
        k.start_scheduler().unwrap();
    });
    SWITCHES.store(0, SeqCst);
    guard
}

pub fn without_interrupts<R>(f: impl FnOnce() -> R) -> R {
    enter();
    let out = f();
    exit();
    out
}

pub fn with_kernel<R>(f: impl FnOnce(&mut K) -> R) -> Option<R> {
    without_interrupts(|| {
        // SAFETY: one test at a time, and no kernel call nests in another.
        let slot = unsafe { &mut *KERNEL.0.get() };
        slot.as_mut().map(f)
    })
}

pub fn yield_now() {
    PENDING.store(true, SeqCst);
    take_switch();
}

/// The entry point the seam last armed a task with, or zero.
pub static ENTRY: AtomicUsize = AtomicUsize::new(0);

pub fn arm_task(_: TaskHandle, entry: extern "C" fn(usize) -> !) -> bool {
    ENTRY.store(entry as usize, SeqCst);
    true
}

pub fn where_it_runs(_: usize) -> usize {
    0
}

/// Set by a test that expects [`die`], which a panic could not report: it
/// would have to unwind out of an `extern "C"` function.
pub static EXPECT_DEATH: AtomicBool = AtomicBool::new(false);
pub static DIED: AtomicBool = AtomicBool::new(false);

pub fn die() -> ! {
    if EXPECT_DEATH.load(SeqCst) {
        DIED.store(true, SeqCst);
        loop {
            std::thread::park();
        }
    }
    panic!("the seam called die()")
}

#[macro_export]
macro_rules! note {
    ($($arg:tt)*) => { ::std::eprintln!($($arg)*) };
}
