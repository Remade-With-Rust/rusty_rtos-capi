//! What `seam/abi.rs` asks a cell for, on rv32 with the shipped RISC-V port.
//!
//! The kernel is real and single-threaded here: `yield_now` raises the
//! software interrupt, which stays pending because `mie.MSIE` is clear, so a
//! call returns to the row that made it. A row that has to BLOCK sets
//! [`RESUME`], and the yield then runs ticks until the caller is current again.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rusty_rtos_core::config::Config;
use rusty_rtos_core::handle::TaskHandle;
use rusty_rtos_core::tick::Bits32;
use rusty_rtos_core::trace::{Event, Trace};
use rusty_rtos_kernel_core::{list_slots_for, lists_for, Kernel};
use rusty_rtos_port_riscv::RiscvPort;

/// The QEMU M3 cell's numbers, with smaller arenas.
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

pub const TASKS: usize = 16;
pub const QUEUES: usize = 24;
const SLOTS: usize = 128;
pub const TIMERS: usize = 8;
const GROUPS: usize = 4;
pub const BUFFERS: usize = 4;
const BYTES: usize = 1024;
pub const STACK_WORDS: usize = 512;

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
    RiscvPort,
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
    SLOTS,
    BUFFERS,
    BYTES,
    TIMERS,
    GROUPS,
    { <CapiConfig as Config>::TIMER_QUEUE_LENGTH },
>;

struct KernelCell(UnsafeCell<Option<K>>);
// SAFETY: one hart, no interrupt enabled, and every access is through
// `with_kernel`, which masks them besides.
unsafe impl Sync for KernelCell {}
static KERNEL: KernelCell = KernelCell(UnsafeCell::new(None));

/// Create the kernel and the task every row runs as.
pub fn boot() {
    let made = K::new(RiscvPort::new(), NoTrace);
    // SAFETY: called once, before anything else touches the cell.
    unsafe { *KERNEL.0.get() = made.ok() };
    with_kernel(|k| {
        assert!(k.create_task("bench", 3).is_ok());
        assert!(k.start_scheduler().is_ok());
    });
}

pub fn without_interrupts<R>(f: impl FnOnce() -> R) -> R {
    riscv::interrupt::free(f)
}

pub fn with_kernel<R>(f: impl FnOnce(&mut K) -> R) -> Option<R> {
    riscv::interrupt::free(|| {
        // SAFETY: interrupts are masked and there is one hart.
        let slot = unsafe { &mut *KERNEL.0.get() };
        slot.as_mut().map(f)
    })
}

/// When set, a yield delivers ticks until the bench task runs again.
pub static RESUME: AtomicBool = AtomicBool::new(false);

pub fn yield_now() {
    rusty_rtos_port_riscv::raise_switch();
    if RESUME.load(Ordering::Relaxed) {
        resume();
    }
}

#[cold]
#[inline(never)]
fn resume() {
    with_kernel(|k| loop {
        k.switch_context();
        if k.current().index() == 0 {
            return;
        }
        k.increment_tick();
    });
}

static ARMED: AtomicUsize = AtomicUsize::new(0);

/// Records the arming; no row starts a C task.
pub fn arm_task(handle: TaskHandle, _entry: extern "C" fn(usize) -> !) -> bool {
    ARMED.store(handle.index() as usize, Ordering::Relaxed);
    true
}

pub fn where_it_runs(_: usize) -> usize {
    0
}

pub fn die() -> ! {
    riscv_semihosting::debug::exit(riscv_semihosting::debug::EXIT_FAILURE);
    loop {}
}

#[macro_export]
macro_rules! note {
    ($($arg:tt)*) => { ::riscv_semihosting::hprintln!($($arg)*) };
}
