# rusty_rtos-capi — the ledger

Every number this package claims, with the run that produced it. A row
without a method is not a number. Counters before clocks; an external oracle
before a self-metric; the method line names the machine, the pinning, the arm
order and the null-arm floor for anything timed.

## A wrong handle to the queue-set select (2026-12-25)

**Method.** As the entry below: rv32imac, `-O2`, no LTO, QEMU icount
`minstret`, the same 45 rows and one new. Before is e642cf3, after cf9abb8.

39a8238, below, was wrong. It made `xQueueSelectFromSetFromISR` receive into
a local one pointer wide, and a receive writes the item size of the queue it is
given. A handle to an ordinary queue of 8-byte items put the item's upper word
on the saved return address of a 32-bit target; on rv32 the caller resumed at
0x41414140. An independent review found it. No row passed a wrong-kind handle,
so no anchor moved, and seam-gate ran only where a pointer is eight bytes.

**What a queue that is not a set answers now:** NULL, at once, with its item
still there, from both selects. `queue.c` returns the item as if it were a
handle. The kernel's select answers NULL only when the item cannot be one.

| commit | defect | cost |
|---|---|---|
| c4caf32 | the overwrite, and an item answered as a member | set_select 10638 -> 10750 (+1.1%): 1 a call for the wider local, 13 for the refusal |
| 9e07aff | the task-side select took the item, and could answer it as a member | set_select 10750 -> 10814 (+0.6%) |
| 7d41afc | `pvPortMalloc`'s arena was 8-aligned only where a `u64` is; on i686 Linux it was not | none |

No other row and no anchor moved. 39a8238 saved 25 instructions a call; 11 of
them stand. The new row, `set_wrong_kind`, is 2609: both selects on queues of
8, 4, 2 and 0 bytes, on a semaphore and on NULL. Before c4caf32 it crashed.

| idea | result |
|---|---|
| the wider local alone, no refusal | set_select 10646 (+8), and an ordinary item is still answered as a member |
| the set test on the C handle, decoded a second time in the task-side select | set_select 10910, against 10814 on the decoded one |

`hosted/seam-gate` passes clippy with warnings denied (17aa3a0: six lints in
`seam/abi.rs`, none allowed away) and has a CI job on x86_64 and i686 Linux
(cf9abb8). The job's steps were run by hand in Ubuntu; the workflow has not
run yet. The rv32 rig is still run by hand only.

**The C still agrees.** `hosted/capi-host`, Windows, default length, cf9abb8,
one run each: 25 of 25 on one core, 17 of 17 on two, `MessageBufferAMP` 1 of 1.
Not run: Linux and the QEMU Cortex-M3 cell.

## Instruction count of the C ABI: sixteen wins in eight areas (2026-12-25)

**Method.** `bench/rv32-ir`: rv32imac, `-O2`, no LTO, QEMU `-icount shift=0`,
`minstret`. 45 rows, each with an anchor over every answer and every byte
written; two runs are identical and no anchor moved in any commit. The rows
call `seam/abi.rs` through opaque `extern "C"` pointers on the real kernel and
the shipped RISC-V port, so each includes the kernel's own work. Before is the
bench commit, 0e475f1; after is the last code commit, f9df5bd, fixes included
(set_select: 9e07aff).
Every commit was measured again, in order, for this entry.

| row | before | after | |
|---|---:|---:|---:|
| core_item | 6083 | 2964 | -51.3% |
| core_item_odd | 6915 | 4800 | -30.6% |
| queue_isr | 9248 | 6768 | -26.8% |
| set_read | 10354 | 8026 | -22.5% |
| queue_word | 9248 | 7504 | -18.9% |
| queue_overwrite_peek | 4702 | 3902 | -17.0% |
| queue_odd | 9628 | 8721 | -9.4% |
| set_select | 11878 | 10814 | -9.0% (was -10.4% before the fixes above) |
| timer_expiry | 4801 | 4369 | -9.0% |
| libc_string_odd | 1907 | 1744 | -8.5% |
| notify_odd | 7768 | 7176 | -7.6% |
| task_create_odd | 7556 | 7038 | -6.9% |
| timer_create_odd | 6772 | 6340 | -6.4% |
| task_create | 6529 | 6132 | -6.1% |
| libc_string | 909 | 858 | -5.6% |
| timer_create | 5281 | 5033 | -4.7% |
| notify_isr | 4408 | 4216 | -4.4% |
| stream | 12559 | 12175 | -3.1% |
| notify | 4737 | 4601 | -2.9% |
| libc_sprintf | 2551 | 2481 | -2.7% |
| message | 12438 | 12150 | -2.3% |
| semaphore | 7529 | 7393 | -1.8% |
| notify_block | 4718 | 4667 | -1.1% |
| timer_command_isr | 7650 | 7582 | -0.9% |
| event_group | 10097 | 10021 | -0.8% |
| queue_block | 8975 | 8921 | -0.6% |
| queue_create | 2316 | 2324 | **+0.3%** (a fix) |
| stream_isr_long | 6420 | 6460 | **+0.6%** (a fix) |

The other 17 rows did not move.

| area | commit | what | its row |
|---|---|---|---|
| item copy | 9bafc56 | a fixed-width load, not a `memcpy` call | core_item 6083 -> 4612 |
| item copy | 0931dc0 | a fixed-width store | core_item 4612 -> 2964 |
| item copy | 6042536 | the item size is a plain load | queue_isr 6864 -> 6768 |
| queue sets | 39a8238 | select in an ISR is a receive in an ISR (unsafe as it stood: see above) | set_select 11094 -> 10894, of which 88 stand |
| queue sets | 376ff33 | "a set" is an item size, not a second table | set_read 8362 -> 8210 |
| notify | 6e1d17b | read and replace in one critical section | notify_odd 7768 -> 7280 |
| notify | 556687a | the same in an ISR | notify_isr 4408 -> 4240 |
| notify | ae148f1 | the start tick inside the first attempt | notify 4705 -> 4625 |
| blocking calls | 6c5d86e | the spin report out of line | queue_word 7616 -> 7504 |
| stream buffers | 7fba6aa | the wait is one cold call | stream 12431 -> 12175 |
| stream buffers | d9580e4 | the trigger-test accounting out of line | stream 12175 -> 12143 |
| C strings | 5769f78 | a name is scanned for its NUL once | task_create 6529 -> 6140 |
| C strings | c79997f | counts that index an object do not saturate | libc_string 909 -> 858 |
| timers | 475264f | no fences on the daemon's own ring | timer_expiry 4801 -> 4369 |
| timers | 737f314 | one borrow for the four ISR commands | timer_command_isr 7650 -> 7582 |
| tasks | 23f2822 | no fences on the C entry's stores | task_create 6140 -> 6124 |

Sixteen commits. Item copy and notify have three wins, queue sets, stream
buffers, C strings and timers two, blocking calls and tasks one.

**Correction.** 475264f's body credits it with timer_create 5094 -> 5045 and
timer_create_odd 6439 -> 6355. Measured again, it is 5033 -> 5025 and
6340 -> 6330; the rest (5094 -> 5033, 6439 -> 6340) is c79997f's, which said
no other row had moved.

**Refuted, with what they cost.**

| idea | result |
|---|---|
| the set flag as bit 8 of the size word | queue_word +48, set_read +40, set_select +24 |
| the kernel's own ISR select | set_select -456, queue_isr +160: a second caller stops the kernel's receive being inlined |
| one match over both notify arms' kernel answer | notify +96 |
| the cold wait for the other ten blocking calls, ticks tested inside | notify -72, set_select -72; queue_block +96, notify_block +159 |
| the same, ticks tested in the caller | notify -56; queue_block +108, notify_block +120, set_read +80 |
| `name_from` by way of `text_from` and an empty default | core_name +140, core_name_odd +168 |
| a timer's name with the terminator split off | timer_create +32, timer_create_odd +16; as two loops +72, +47 |
| one borrow for the task-side timer commands | timer_command +48 |
| a NULL test before the handle is decoded, task-side stream calls | stream +96, message +72 (after it: +32, +24) |

**A fence is not free to remove because one hart cannot tell.** Three stores
could have lost theirs and keep them. ITEM_SIZES (queue_create would go 2324
-> 2308), IS_TRIGGER_BUFFER (no row) and a timer's callback (timer_create
5033 -> 5025, taken in 475264f, given back in bad2f8b) are all written after
the kernel's critical section has been left and before the C stores the handle.
The store's trailing fence is all that puts them in that order for a second
hart. A task's C entry is written inside the section, so its fences were spare.

**Fixed on the way**, each with a test that failed first unless it says
otherwise. `hosted/seam-gate` is new: the seam called as C calls it, with no C
toolchain. Nothing in the workspace compiles `seam/abi.rs`.

| commit | defect | cost |
|---|---|---|
| 7c7a2c8 | a reused queue slot kept its last occupant's item size and set flag | queue_create +40 |
| bad2f8b | the timer callback's order, above (no test can show it here) | timer_create +8 |
| 23bf9f5 | `xTaskCreate` wrote the handle after the new task could have run | task_create +8 |
| 37f93ee | `vTaskDelay(0)` did not yield | none |
| 1b4b461 | a NULL stream-buffer pointer became a slice | stream +32, message +24, stream_isr_long +40 |
| f9df5bd | a C task that returned spun in silence | none |

**The C still agrees.** `hosted/capi-host`, Windows, default length, f9df5bd:
25 of 25 demo files on one core (2 runs of 2), 17 of 17 on two cores (2 of 2),
`MessageBufferAMP` 1 of 1. Not run for this entry: Linux, the QEMU Cortex-M3
cell, and the 30,000-tick runs.

## Two cores, and the cells back on today's kernel (2026-10-04)

**Method.** `hosted/capi-host`, `KAIROS_CAPI_TICKS=30000` (three checker
samples), Windows 11 (MSVC) and WSL Ubuntu (gcc 15.2, pthreads), on a box at
~84% CPU from other work; the QEMU Cortex-M3 cell at its default length.
Every verdict is the demo file's own checker. Kernel 2416bd8, port with the
two changes below.

| cell | demos | runs passed |
|---|---:|---:|
| one core, Windows | 25 | 3 / 3 |
| one core, Linux | 25 | 3 / 3 (5 / 5 in the A/B below) |
| one core, QEMU Cortex-M3 | 25 | 1 / 1 |
| **two cores**, Windows | 17 | 3 / 3 |
| **two cores**, Linux | 17 | 5 / 5 |
| two cores, port poisoned to report core 0 always | 17 | **0 / 1** -- core 1 "never ran" |

**The cells had not compiled since the kernel moved.** The kernel type gained
its timer-command const generic, a handle's index widened to u32 (`usize::from`
is defined only from u16), `items_for` became `list_slots_for`, and the
Cortex-M port's `init_stack` became `unsafe fn`. Fixed (63b21d9); the
generated header is unchanged -- the 32-bit-only header on the
`wip/32bit-header-types` branch would break the 64-bit hosts and is not taken.

**A Linux-only host-port defect, found by the two-core work and present on
one core.** One-core Linux, 30,000 ticks, before: 3 of 3 runs broke the
identity check ("this thread is task 77, the kernel believes 43": SUICID1
running while CREATOR was current), one failing outright. A slot reused by
`death.c` kept its last occupant's run permit and freeze when the tick had
frozen that thread between grant and take. Interleaved A/B on one binary pair
under the same load: clearing only the grant -> `TimerDemo.c:1132` in 4 of 4
(the stale freeze turned the next grant into a thaw of nothing); not
clearing -> one stale grant and one identity break per run. Clearing both:
5 of 5 pass, 0 identity breaks, the case met in 4 of 5 runs.

**Two cores, and why seventeen.** The permit passes at every top-level
kernel call's return (the C oracle's two-core turn rule), at every tick, and
on a 200 µs slice, and a tick that owes the interrupted core a switch takes
it there. Two coarser rules were measured and rejected: turns only at the
tick passed all 25 -- by hiding the overlap -- and passing only on an owed
cross-core yield failed `GenQTest.c:564` five of five. With the fine rule
the files FreeRTOS itself fails on two cores fail here too, at the same
lines (`GenQTest.c:564` reproduced; the C oracle's two-core verdicts are
`rusty_rtos_demo`'s `smp_conformance` pins); they are excluded by name with
the C's verdict, and `death.c` as undefined on two cores. One setting
differs: `configSTREAM_BUFFER_TRIGGER_LEVEL_TEST_MARGIN 1` -- with 0,
`StreamBufferDemo` beside `flop`/`flash` had 17-22 trigger receives a tick
late per run and never two; with 1 it passes. Without it the late receive is
the host OS waking a thread, not the kernel: the bytes match the blocked
ticks exactly.

## The build fact (2026-09-09)

| gate | result |
|---|---|
| `cargo check --workspace` on the host | passes at scaffold |
| `cargo check -p rusty_rtos-capi-core --no-default-features` and `--features alloc` on `thumbv7em-none-eabihf`, `thumbv8m.main-none-eabihf`, `riscv32imac-unknown-none-elf`, `riscv32imafc-unknown-none-elf` | passes at scaffold (`kairos check`) |
| `cargo clippy --workspace --all-targets -- -D warnings` under the workspace lint policy | clean at scaffold |
| `cargo deny check` | see the hardening plan's H-08 row |

The scaffold row above is superseded by everything below it: the package has
run on a chip and on a host, and the numbers are the demos' own.

## K6 — 26 demo files, and the four defects the five new ones found (2026-09-12)

Five more files from `Demo/Common/Minimal` now run: `TimerDemo`, `flop`,
`MessageBufferDemo`, `comtest` and `flash` — and `MessageBufferAMP` in a
binary of its own. Twenty-six files, twenty-five of them reporting their own
verdict.

| | each alone | together | together, sustained |
|---|---:|---|---|
| QEMU Cortex-M3 | 25/25 | **25/25** | **25/25** |
| host, Windows threads | 25/25 | **25/25** | **25/25**, 3 runs of 3 |
| host, Linux pthreads | 25/25 | **25/25** | **25/25**, 3 runs of 3 |
| `--features amp`, its own binary | **1/1** | — | — |
| `flash.c` | ran; **no checker of its own**, never counted | | |

**Which files were added was decided by the linker, not by preference.** The
undefined symbols of all 33 compiled files were diffed against the 89 the
seam exports, per file. Nine of the twelve that were not running needed
NOTHING from the kernel — only C library functions and a demo project's
board drivers. That is what made this worth doing now: no new ABI surface.

### The four defects

1. **`pcTimerGetName` returned an empty string.** The kernel keeps a
   timer's name in a fixed-width `Name`, which is a Rust string with a
   length, so there was no NUL-terminated buffer to hand back that outlived
   the call — and returning `""` was the honest placeholder. It passed every
   demo in the corpus and failed on the FIRST LINE of the one that looks:
   `TimerDemo.c:304` is `configASSERT( strcmp( pcTimerGetName( t ), "FR
   Timer" ) == 0 )`. Fixed in the SHIM rather than the kernel: NUL
   termination is an ABI representation, and FreeRTOS's own answer is a
   `char pcTimerName[]` inside the timer object, which is what
   `TIMER_NAMES` now is.

2. **The timer daemon slept beside its queue instead of waiting on it — and
   the kernel could not express anything else.** `TimerDemo.c:469` stops an
   auto-reload timer and asserts on the next line that it is inactive; its
   own comment says why it may, "this will appear to happen immediately to
   this task because this task is running at a priority below the timer
   service task". That only holds if posting the command PREEMPTS.

   The kernel gets that right — `queue_send_generic` calls `port_yield` when
   a send removes a waiter from the queue's receive list — but our daemon was
   never on that list. `process_one_timer_command` hardcoded a **zero** block
   time, so the daemon polled, found the queue empty and `delay(1)`ed onto the
   DELAYED list. No waiter, nothing to preempt for, and being higher priority
   bought it nothing.

   Two tests now pin both halves in the kernel itself, with a port that
   counts switch requests: a send to a parked higher-priority receiver asks
   for one, and a send with no waiter correctly asks for nothing. The second
   is the one worth having — without it, a reader who finds the send not
   yielding concludes the send is broken.

   `process_one_timer_command` now takes the block time.
   `prvProcessTimerOrBlockTask`'s own number — the time to the next expiry —
   is what both cells pass. The corpus runner and the no-panic gate pass 0,
   so their behaviour is unchanged and all 19 scenarios stayed
   byte-identical.

   **Measured, at the failure:** `daemon: worked=17 parked=14 polled=0 fell
   back=10`. `polled=0` refuted "it never blocks"; `fell back=10` was the
   answer — the timed-out arm still slept.

3. **`MESSAGE_LENGTH_BYTES` disagreed with the C by four bytes on a 64-bit
   host.** `configMESSAGE_BUFFER_LENGTH_TYPE` defaults to `size_t`, so the C
   spends eight bytes per message on a host and four on the chip. The Rust
   `Config` trait defaults it to 4 and neither cell said otherwise, so
   `xMessageBufferSpaceAvailable` came back four short of the demo's own
   arithmetic and `MessageBufferDemo.c:262` failed on the first message.

   **The trait's own doc had predicted it** — "a configuration that claims to
   match a given kernel has to say which" — and nobody said. It is the same
   class as `configTIMER_QUEUE_LENGTH 10` against `2`: compiles cleanly on
   both sides, wrong on one port only. It is now DERIVED from the target in
   `rusty_rtos-capi-core::ctypes`, where the C's widths already live, so
   there is nothing left to get wrong.

4. **The default run was shorter than the period the checkers are written
   against.** `CHECK_PERIOD_TICKS` is 10,000 because `main_full.c`'s check
   task is; the default run was 3,000. So the default asked "has your counter
   moved" before any demo had been given a period to move it in — the weak
   form, which this ledger already said, but worse than weak: it produces
   FALSE FAILURES. One arrived the moment `flop.c` joined the set. Its four
   never-blocking tasks sit at the idle priority, which is where
   `TaskNotifyArray`'s task also sits, so that demo got a fifth of the CPU it
   used to, needed more than 3,000 ticks for one test pass, and reported FAIL
   at 3,000 while passing three times over at 30,000. The default is now one
   full check period.

### And one defect in the harness's own new code, which is the instructive one

The serial loopback returned `Wait::Blocked` to the C **as failure**. In this
kernel `Blocked` means "call again when this task next runs", and every queue
function in `seam/abi.rs` loops on it; my `xSerialGetChar` did not.
`comtest.c`'s receive loop advances its expected byte whether or not a byte
arrived, so one spurious failure per character desynchronised the sequence
permanently, and its checker said NO for the rest of the run.

The bytes were in perfect order the whole time. A one-line trace said so —
`WIRE rx FAILED` before every single `WIRE rx 65` — and that is the whole
diagnosis: **a driver that gets the retry protocol wrong looks exactly like a
kernel that loses data.** Worth recording because the next person to write a
consumer of this ABI will reach for the same shortcut. After the fix: 3,024
bytes transmitted, 3,024 received, in order, both ports.

### What could not be added, and why it is about the demo files

| constraint | files |
|---|---|
| duplicate symbols — they are ALTERNATIVES | `flop.c` / `sp_flop.c` (`vStartMathTasks`), `comtest.c` / `comtest_strings.c` (`xAreComTestTasksStillRunning`) |
| a process-wide macro | `MessageBufferAMP.c`'s `sbSEND_COMPLETED` — now in its own binary, as the oracle does it |
| the timer command queue | `flash_timer.c` starts timers before the scheduler; `TimerDemo.c` fills that queue deliberately and asserts every start succeeds, so it fails. **Raising the queue length cannot help** — TimerDemo sizes its test from that macro |
| **no checker at all** | `flash.c`, `flash_timer.c`: a start function and nothing else |
| a board header | `IntQueue.c` |

So **no single binary can ever run all 34**, and two of the 34 can never
report a verdict. `docs/plans/rusty_rtos-capi.md` §4b carries the arithmetic
and puts co-routines, static allocation and `IntQueue` as three separate
decisions.

### Where `sbSEND_COMPLETED` lands when the kernel is Rust

Worth its own note. In the C the macro is expanded by `stream_buffer.c`,
which we do not compile — so there is no macro to override. The Rust kernel
is the thing that decides what a completed send does, and it already had the
seam: `TickHook::send_completed` answering `true` means "handled, do not
notify", which is exactly the macro's contract. The AMP cell implements that
one method and the unmodified demo works.

### The board drivers are a demo PROJECT's files, not the ABI's

`seam/board.rs` supplies `vParTestSetLED`, `vParTestToggleLED`,
`vParTestInitialise` and four serial functions. None is a FreeRTOS API, so
none is in `symbols.rs` or the generated header — claiming otherwise would
be a lie about what FreeRTOS exports. That left them audited by nothing,
which `seam/board_gate.c` fixes the same way the header gate does: include
the oracle's own `partest.h` and `serial.h`, take the address of each, keep
the table `volatile` so the linker cannot discard the check.

The serial port is a **loopback** because that is what `comtest.c` asks for
in words: "a loopback connector should be used so that everything that is
transmitted is received". The wire is a kernel queue, so the driver is also
a consumer of the thing under test.

## K6 — 21 of 21 unmodified C demo files, two ports, three platforms (2026-09-11)

The kill test reads "the unmodified C standard demo tasks link against
`rusty_rtos-capi` and pass **on Posix, then on QEMU M3**". Both halves now
run, in the other order, and the reason for the inversion is recorded below.

| cell | port | stacks | each alone | all together |
|---|---|---|---|---|
| `firmware/mps2-an385-qemu-capi` | `rusty_rtos_port-cortex-m`, QEMU `mps2-an385` | a static arena plus `init_stack` | **21/21** | **21/21**, reproducible |
| `hosted/capi-host`, Windows | `rusty_rtos_port-host`, Win32 threads | the operating system's | **21/21** | **21/21**, 3 runs of 3 |
| `hosted/capi-host`, Linux | the same crate, pthreads | the operating system's | **21/21** | **21/21**, 3 runs of 3 |

Method: `cargo run --release` in each cell; 3,000 ticks at 1 kHz; every
verdict is the demo file's OWN checker, never ours.
`KAIROS_CAPI_ONLY=<name>` runs one file alone, which is how an
individually-pass/together-fail is told from a broken symbol. The together
runs: 60 tasks, 25 queues, 3,000 of 3,000 ticks on both; QEMU's deepest
stack 122 of 512 words; the host 17,929 switches.

### How hard the question is, and it was not hard enough

The demos ship with a check task that asks every checker **periodically**
and latches any failure. `Demo/Posix_GCC/main_full.c`:

```c
const TickType_t xCycleFrequency = pdMS_TO_TICKS( 10000UL );
```

Asking once at the end of a 3,000-tick run is the WEAKEST form of that
question. It asks "did this counter ever move", not "is it still moving",
and `xAreTaskNotificationArrayTasksStillRunning` only exercises its
course-cycle branch every THIRD call, so one call never runs that half at
all.

Both cells can now sample at the demos' own cadence
(`KAIROS_CAPI_TICKS=30000` gives three checks 10,000 ticks apart), and a
demo passes only if EVERY sample passed. That is strictly stronger, and it
found **seven** more defects — including three the weak form had been hiding
on BOTH ports, and one that turned the host's together-run from a coin
flip into 3 clean runs of 3. It is **not yet clean**: see "What sustained
checking still says" below.

Saying it plainly: the row above is 21/21 at a check strength the demos
would call generous.

Nothing about the C is patched, wrapped or regenerated. The demo files come
straight out of the pinned `oracle/` checkout and are compiled against the
oracle's own `FreeRTOS.h`, `task.h` and `queue.h`. The only file either cell
hands the C side is a `FreeRTOSConfig.h`, which every FreeRTOS application
supplies.

### One seam, two ports, six names

`seam/abi.rs` is ONE file compiled into both cells, not two files kept in
step. It names no chip and no host: everything platform-shaped is one of six
names the cell supplies — `yield_now`, `without_interrupts`, `note`, `die`,
`with_kernel`, `arm_task` (plus `where_it_runs`, for diagnostics).

That the list is that short is the finding. A C ABI over a stackless kernel
reads as though it must be full of architecture, and it is not.

`BaseType_t` is 32 bits in one cell and 64 in the other, and neither the
seam nor a demo file needed a line changed for it — both are written in
terms of the typedef rather than a width.

### Why the order inverted, and what closed it

The Kairos kernel is stackless: a blocking call answers `Wait::Blocked`,
meaning "call again when this task next runs". A C task cannot work that way
— `vTaskDelay` must return *later*, with its locals intact — so it needs a
real stack, and there was no host port that had one: the three real ports
were bare-metal and the sim port is stackless.

`rusty_rtos_port-host` is what closed it: one OS thread per task, a single
run permit, and a tick thread that can freeze whichever thread holds it.
The stacks are the operating system's. Its own kill test is
`rusty_rtos_port/firmware/host-kernel`.

### Defects closed, with the instrument that found each

1. **A port's critical section ENABLED interrupts instead of RESTORING
   them.** `CortexMPort::exit_critical` ended its outermost section with an
   unconditional `cpsie i`. `xTaskCreate` masks interrupts around "create
   the task" plus "give it a stack" — a task that is schedulable without a
   stack is one `PendSV` can pick and run at `SP = 0` — and the kernel's own
   `create_task` takes a critical section internally whose exit unmasked
   interrupts inside that supposedly-atomic pair. `StreamBufferDemo`'s echo
   server creates its client at a HIGHER priority than its own, which is
   the case that makes the new task the obvious next choice, and the run
   faulted to `pc = 0` about 360 ticks later, **in a different task, on a
   stack it did not own**. The tell was in the port's own file:
   `set_interrupt_mask_from_isr`/`clear_interrupt_mask_from_isr` had always
   saved and restored; the other pair had not.
2. **A queue SET had no item size, and its items were not translated.**
   `xQueueCreateSet` never registered one, so `xQueuePeek` on a set copied
   ZERO bytes and returned `pdPASS`, leaving the caller's handle at whatever
   it already held. And a set's items are member HANDLES, which cross the
   seam as `to_raw() + 1`: `xQueueSelectFromSet` translated them because it
   returns a handle directly, while peek and receive copied bytes and had no
   way to know what the bytes meant.
3. **The deferred `FromISR` work was routed nowhere.**
   `xEventGroupSetBitsFromISR` defers to the daemon task, which asks the
   application's `TickHook::pended` what to do with it. Both cells used
   `NoTickHook`, whose `pended` is a no-op, so the deferral was accepted,
   counted as `pdPASS`, and dropped. `EventGroupsDemo` set bits from the
   tick hook ten times and read `0x00` back every time.
4. **A 32-bit assumption in a table of pointers.** `CEntry` kept a C task's
   function pointer in an `AtomicU32`, which is correct on a Cortex-M3 and
   truncates every pointer on a 64-bit host. The first task to start jumped
   into nowhere and the process died with an access violation before a line
   of C ran.
5. **A 32-bit assumption in the demo declarations.**
   `vStartGenericQueueTasks(uxPriority: u32)` against the C's
   `UBaseType_t` — same width on ARM, not on the host, where the top half of
   the argument register was undefined.
6. **The host ran under the wrong identity between kernel calls.** On a
   chip the running task is whatever `PendSV` last restored, so the CPU
   FOLLOWS `Kernel::current` continuously. On a host the running task is an
   OS thread and nothing made it follow: a kernel call that moved `current`
   left the thread executing as somebody else until the next explicit
   yield, and every API that takes `NULL` to mean "the calling task" then
   named the wrong one. `GenQTest` caught it — `vTaskPrioritySet( NULL,
   genqMUTEX_LOW_PRIORITY )` executed by `MuLow`'s thread while the kernel
   believed `MuHigh` was running, so the HIGH priority task was set to low,
   and the assertion that noticed was three hundred lines away and about
   something else.

Two more were found by the port's own reasoning and fixed before they cost
a session: a task's voluntary handover could interleave with the tick
thread's, and `pend_switch` took a switch where `PendSV` would only have
PENDED one — re-entering the kernel from inside a kernel call.

### Five more, found only by asking the question properly

Every one of these was invisible to a single end-of-run check, and four of
the five were on **both ports** — so none of them is a host artefact.

7. **A self-deleted task was never reclaimed.** `prvCheckTasksWaitingTermination`
   is the idle task's other job in the C and is not optional: a task that
   deletes ITSELF cannot free its own slot, so the kernel defers and the
   idle task collects. Both cells' idle tasks only yielded, so the slots
   accumulated. `death.c`'s checker asserts the live task count stays
   within three of where it started; it took a 12,000-tick run to drift
   past that, and it failed **identically on both ports**, which is what
   said it was not a port bug.
8. **A software timer's callback was routed nowhere.** `TickHook::timer` is
   the daemon asking the application what a timer callback means — the same
   seam `pended` is, and a no-op for the same reason. And the table holding
   the `TimerCallbackFunction_t` was an `AtomicU32`, the same truncation
   that killed `CEntry` on a 64-bit host, sitting behind a comment of mine
   claiming it was "a small number, not a pointer". It was not.
9. **The timer daemon was half a daemon.** `prvTimerTask` has two halves —
   `prvProcessTimerOrBlockTask` for expiries and `prvProcessReceivedCommands`
   for commands — and both cells had only the second. So `xTimerStart`
   worked, the kernel put the timer on its list, and nothing ever took it
   off: `made=1 started=1 expiries=0`. `TaskNotify.c` starts a one-shot
   timer and blocks on `xTaskNotifyWait( ..., portMAX_DELAY )` for its
   callback, so its task blocked at tick 200 and was still blocked 29,800
   ticks later.
10. **`vTaskSuspend` did not clear a pending notification wait.** A KERNEL
    finding, and a precise one. `tasks.c`:

    ```c
    if( pxTCB->ucNotifyState[ x ] == taskWAITING_NOTIFICATION )
    {
        /* The task was blocked to wait for a notification, but is now
         * suspended, so no notification was received. */
        pxTCB->ucNotifyState[ x ] = taskNOT_WAITING_NOTIFICATION;
    }
    ```

    Not tidying: `eTaskGetState` calls a task on the suspended list BLOCKED
    rather than SUSPENDED if any notification slot is still waiting, so
    leaving the flag set makes a suspended task report as blocked for ever.
    `TaskNotify.c:498` asserts exactly that, inside a timer callback that
    suspends a task which is waiting for a notification.
11. **The two halves of one configuration disagreed.**
    `FreeRTOSConfig.h` said `configTIMER_QUEUE_LENGTH 10`; the Rust
    `CapiConfig` said `2`. That queue is where
    `xEventGroupSetBitsFromISR` and `xTimerPendFunctionCall` post their
    deferred work, so a burst was dropped. The config file's own header
    warns about exactly this — "the two halves have to AGREE, and where
    they must, it is written down" — and this is the class of bug it
    warns about: it compiles cleanly on both sides.
12. **An ISR half's wake-up was dropped on the floor.** The tick handler
    asked `increment_tick` whether to switch BEFORE running the demos' ISR
    halves, and `xNotifyTaskFromISR` passes NULL for
    `xHigherPriorityTaskWoken` as the C allows — so a task woken by an ISR
    half stayed ready and unscheduled until something else happened to
    yield. The seam now remembers it and the cells OR it into the switch
    decision, which is where `portYIELD_FROM_ISR` would be.

### One deliberate deviation from `main_full.c`, and it is the only one

`TaskNotifyArray` is commented out three times in upstream's authoritative
demo — its start, its check AND its ISR half — so upstream does not run it
at all. We do. Copying upstream's commented-out ISR line while
uncommenting its start line is not fidelity, it is half a configuration: the
demo blocks forever waiting for a notification nothing will send. So the
cells call `xNotifyArrayTaskFromISR()`, and the demo passes sustained
checking (`isr calls=54 delivered=54`, `waits=3999`, `takes=108`).

### What sustained checking says, now that it is clean

| 3 checks, 10,000 ticks apart | each alone | all 21 together |
|---|---|---|
| QEMU M3 | 21/21 | **21 / 21** |
| host | 21/21 | **21 / 21** |

It did not start there. Every failure it found read `ok NO NO`: the demo
passed the first check and never recovered. That pattern was worth more
than the count. A counter that merely failed to advance in one window
recovers at the next check and reads `ok NO ok`; one that never recovers
has STOPPED, and a demo whose checker latches a sticky error flag can do
nothing else. So they were never slow demos — they were stopped ones, and
that read the diagnosis before any instrument was built.

The two causes it exposed were not the same kind of thing: one was a defect
in our port, the other was the emulator running out of CPU. Telling those
apart is the whole of the work below.

### Where that led: a port that did not say it commits the switch

**Fixed.** `Port::COMMITS_SWITCH` tells the kernel whether the port takes
the switch itself. Every bare-metal port here declares it `true`;
`HostPort` did not, so it defaulted to `false` — and the kernel then
treated itself as STACKLESS, moving `current` inside `port_yield` by
calling `switch_context` directly. The port then switched AGAIN on the way
out.

**Two selections per yield.** The round robin advanced twice, and on a
ready list of two that is the same task every time, for ever.

The trait's own doc names the other half of the cost, and it is the same
sentence that describes a bug I had already worked around: "Between the
two, code runs as a task the kernel no longer thinks is current — and a
blocking call made in that gap parks the wrong task." That is exactly the
identity divergence `GenQTest` found earlier in this session, which I had
patched with a `reconcile()` function in the host cell. With the port
declaring itself properly there is nothing to reconcile, and `reconcile()`
was deleted rather than kept beside its own fix.

| | before | after |
|---|---|---|
| `firmware/host-kernel`, two never-yielding tasks at one priority | 13,489,456 laps against **0** | 6,077,079 against 6,065,221 |
| host C ABI cell, 21 demos, sustained checking | 19/21 | **21/21** |

### How it was found, and the three refutations on the way

The route matters more than the fix, because four plausible causes were
measured and killed first:

* **Arena exhaustion.** Refuted: tasks 114/56, queues 53/35, buffers
  13,372/13,365, heap free constant at 7,584 across the whole run.
* **A global stall.** Refuted: 62k / 64k / 63k switches per 10,000-tick
  period. The system was never slow; individual demos stopped.
* **`integer.c` hogging the CPU** — the one demo that never blocks and
  never yields. Refuted: removing it changed nothing.
* **`xTaskResumeAll` answering `pdTRUE` too often**, which `dynamic.c`
  latches an error on. Refuted by measuring both ports: 2,445 of
  20,840,685 on the host against 2,351 of 8,715,113 on QEMU — nearly the
  same absolute count, and both pass alone.

What did find it was a per-task turn count. `QProdB2` (BlockQ, priority 0)
on 107,299 turns beside `SetB` (EventGroups, priority 0) on **124** is not
a scheduling policy, it is a bug — the two are the same priority.

Then the smallest possible cell, then a probe in the list, then in
`switch_context`. Two tests were WITHDRAWN along the way because they
measured their own call pattern rather than the scheduler: `Kernel::delay`
yields as part of its contract, so a loop that calls `delay` and then
`switch_context` makes two selections and can only sample after the
second. Both are recorded as a note in `system.rs` rather than as
assertions.

### The last one was not ours, and proving that took a histogram

The failing demos' tasks were not blocked. They were **starved by an
equal-priority peer**, which fixed-priority scheduling does not permit: it
says what happens between different priorities and nothing at all about two
READY tasks of the same one. That gap is what `configUSE_TIME_SLICING`
fills, and the C fills it twice over — `xTaskIncrementTick` asks for a
switch whenever more than one task is ready at the running priority, and
`taskSELECT_HIGHEST_PRIORITY_TASK` then takes the NEXT entry rather than
the head.

`StreamBufferDemo` on QEMU M3 was the last demo still failing, and the
temptation with a failure this small is to call it environmental and move
on. That is a claim, and it needed evidence. So it was characterised to the
byte and the tick first:

* the demo's `prvInterruptTriggerLevelTest` blocks a receive for 5 ticks
  while the tick hook adds one byte per tick, and asserts on the exact
  count with **zero** margin;
* of ~290 such receives in a 30,000-tick run, **two** came back with 6
  bytes having blocked 6 ticks — the byte and tick histograms were
  identical, `[_, _, 58, 58, 55, 115, 2, 0, 0, 0]`, so those two really
  over-blocked by one tick rather than being overtaken after waking;
* the host did it **zero** times, with a textbook histogram
  `[_, _, 58, 58, 58, 115, 0, 0, 0, 0]`: levels 2/3/4 return their level,
  levels 5 and 6 both return 5;
* the count was **exactly two whether the run was 30,000 ticks or
  60,000**, beginning at ticks 5,708 and 22,840 — so neither a rate nor a
  startup transient, and a prediction that it tracked the monitor's own
  sampling was tested and refuted (60,000 ticks predicts five, gives two);
* the checker's `xErrorStatus` is **sticky**, so two events poison every
  later check — which is why the pattern read `ok NO NO`.

Same kernel, same seam, same demo file, same C: one port over-blocks twice
and the other never does. What differs between them is not code, it is how
much CPU a tick gets. So the hypothesis was the emulated part running out
of it — and the experiment is the one measurement discipline asks for:
change that single quantity and see whether the effect moves with it.

| cycles per 1 kHz tick | `configCPU_CLOCK_HZ` | over-blocks, 21 demos, 30,000 ticks |
|---:|---:|---:|
| 20,000 | 20 MHz | 2 |
| 40,000 | 40 MHz | 2 |
| **80,000** | **80 MHz** | **0** |

Sixty tasks plus a tick hook that runs every demo's ISR half EVERY tick,
sharing 20,000 cycles, is about 330 cycles per task per tick. At 80,000 the
histogram becomes `[_, _, 58, 58, 58, 115, 0, 0, 0, 0]` — **identical to
the host's**, which has real threads and no budget at all. That identity is
the evidence rather than the pass: the same code given enough CPU produces
the other port's numbers exactly, so what was being measured was the
emulator's throughput and not this kernel.

**The fix is a number in a config, and it is written down as a
measurement.** `configCPU_CLOCK_HZ` and the SysTick reload in `main.rs` are
two ends of one quantity in two languages with nothing checking them
against each other, so both carry the table above in a comment.
`configTICK_RATE_HZ` is untouched at 1000 — every demo counts in TICKS, so
no demo's timing changed; only how much work fits between two of them. The
cost is wall-clock: QEMU now runs 4x the instructions per tick, and a
sustained run takes correspondingly longer. Paid knowingly.

**What was NOT done, deliberately.** The demo's own source documents this
outcome — "an interrupt added another byte to the stream buffer before this
task was able to run" — and ships
`configSTREAM_BUFFER_TRIGGER_LEVEL_TEST_MARGIN` to widen the assertion. One
`#define` would have turned the run green in a minute. No FreeRTOS demo
project sets that margin, and neither do we: it would have hidden the
measurement instead of making it, and a knob that papers over a difference
answers a weaker question than the one this cell exists to ask.

`ready_cursor`, `ready_len`, `ready_items`, `grants_to`, `tick_stats` and
the stream-buffer histograms were added for these two hunts and stayed. "A
ready task is never chosen" has exactly two causes — it is not in the list
the scheduler looks at, or the cursor is not moving — and nothing else can
tell them apart. The histograms are why the last one could be ATTRIBUTED to
the emulator rather than merely blamed on it.

### A dead hypothesis, recorded so nobody re-runs it

`dynamic.c` latches an error when a `xTaskResumeAll()` it expects to be
quiet answers `pdTRUE`, and it is the host's most frequent together-run
failure — so the obvious theory was that a host tick thread makes that
happen more often. Measured, running `dynamic` alone on both ports:

| | `xTaskResumeAll` calls | answered `pdTRUE` |
|---|---:|---:|
| host | 20,840,685 | 2,445 |
| QEMU M3 | 8,715,113 | 2,351 |

Nearly the same absolute count, and **both ports pass alone**. It is not
the discriminator.

### And a defect the diagnosis itself had

The first three probes for the `pc = 0` fault came back clean, including a
spin guard on all twelve retry loops that fired on none of them. The reason
was that there was **no `HardFault` handler**: `cortex-m-rt`'s fallback is
an infinite loop inside an exception that outranks `SysTick`, so a faulting
C task presented as the whole system stopping, silently — indistinguishable
from a deadlock or a starved monitor. Eight lines of handler turned it into
`pc=0x0 cfsr=0x00020000` (INVSTATE) and a slot table naming a task whose
stack pointer was inside somebody else's arena.

Six permanent diagnostics came out of these hunts and stayed: the fault
handler, a stack-paint high-water report, a spin guard on every retry loop,
an invariant check in `pick_next` that refuses a saved stack pointer outside
its own task's stack, a task-state table printed by `configASSERT`, and the
host cell's identity check. The `pick_next` guard's first version
**exempted zero**, which is the worst value: `PendSV` skips its restore when
the incoming slot reads zero, so the outgoing task simply keeps running with
`CURRENT_SP_SLOT` already pointing at somebody else's slot.

### The method that did the work

The failures were all of the same shape — the C gives one `configASSERT`
for a dozen checks, so it can only say "something here is wrong". Three
instruments turned that into line numbers:

* **Replaying the C's sequence through the seam.** `QueueSet.c:1138` covers
  a dozen checks; walking `prvSetupTest`'s calls one at a time and printing
  each answer against the one the C requires named the failing call in one
  run (`KAIROS_CAPI_PROBE=queueset`).
* **Running the failing port against the passing one at the same program
  point.** `KAIROS_CAPI_PROBE=states` prints every task's state and
  priority at each `eTaskGetState`; the two cells' sequences agreed
  exactly at call 0 and diverged at call 1, which is where defect 6 lives.
* **An invariant that can be checked rather than argued.** "The kernel's
  current task is the thread that is running" is true by construction on a
  chip and has to be made true on a host. Asserting it directly named
  defect 6 at the first call that broke it, rather than at the assertion
  three hundred lines later.

### The header is generated, and the compiler audits it

`crates/rusty_rtos-capi-core/src/symbols.rs` holds the ABI as data: **89
symbols** with their C declarations. `tools/derive_symbols.py` re-derives
that table from `seam/abi.rs`, so the two cannot drift; `--check` reports
drift without writing.

The surface grew by exactly one for the host, and for a reason worth
keeping: `ARM_CM3`'s `portmacro.h` expands `portYIELD()` into a write to
the SCB, while `MSVC-MingW`'s expands it into
`vPortGenerateSimulatedInterrupt( portINTERRUPT_YIELD )`. The derived
surface depends on the PORT HEADER the demo files are compiled against, and
the derivation is allowed to notice that.

`kairos_capi.h` is generated at build time and never checked in. Two things
are checked about it, by the toolchain rather than by reading:

* **Compatibility.** `capi/header_gate.c` includes the ORACLE's real
  FreeRTOS headers and then ours, in one translation unit, so a declaration
  of ours that disagrees with FreeRTOS's is "conflicting types" and the
  build stops. It found four on its first run: a handle typed as a flag, a
  `TickType_t` declared as a POINTER where `timers.h` passes it by value, a
  `UBaseType_t` where the C says `BaseType_t`, and an `unsigned long` line
  number against a `uint32_t`.
* **Completeness.** The gate takes the address of every declared symbol
  into a table, so a declaration with no definition is an undefined
  reference at link time. Poison-tested: adding `xKairosPoisonNotDefined`
  produced `rust-lld: error: undefined symbol: xKairosPoisonNotDefined`.

The completeness half was **vacuous on its first attempt**, and only said
so when asked. `--gc-sections` discarded the address table because nothing
called it, and a discarded section's relocations are never resolved:
`llvm-nm` found no trace of it in the ELF. Making it reachable was not
enough either — the compiler proved every `&fn` non-null and folded the
walk to a constant, four bytes with no relocations. `volatile` is what
makes it real, and the table is now `0x160` bytes: 88 × 4, exactly.

### What the host port claims, and what it does not

`firmware/host-kernel` is the port's kill test: the M3 scheduling cell's
experiment moved off the chip. It asserts one thing the M3 cell could not,
because on a chip it is free: **exactly one task is on the CPU at a time**,
though every task is a real OS thread the operating system would happily
run in parallel.

Preemption is not optional and is not cooperative. `integer.c` and
`flop.c` never block and never yield; with `configUSE_PREEMPTION` set they
rely on being taken off the CPU. So the cell's low-priority task never
yields either, and the high task's lap count is the measurement:

| | switches | high-task laps | verdict |
|---|---:|---:|---|
| preemption on | 841 | 40 of an expected 40 | PASS |
| `KAIROS_HOST_NO_PREEMPT=1` | — | **1** of an expected 120 | FAIL, 3 checks |

Freezing an arbitrary thread is a famous way to deadlock, and the reason it
is safe here is narrow: the tick thread takes the critical-section lock
FIRST, and every kernel call and every heap call is inside that lock, so a
thread that is not holding it is not holding a lock of ours. What that does
not cover is a lock we do not own — the C runtime's allocator, or `stdout`
— and the demo files touch neither.

**The Unix backend is written too, and the kill test's "on Posix" clause is
now met on pthreads.** Unix has no call that stops another thread from
outside, so the thread freezes ITSELF: `freeze` sends `SIGUSR1` and the
handler parks the target in `sigsuspend` until `SIGUSR2` arrives — the
shape FreeRTOS's own Posix port uses. Two races had to be closed for that
to be safe, and both are in the handoff rather than the signal:
`pthread_kill` returns when a signal is QUEUED rather than handled, so
`freeze` does not answer until it can observe the target parked; and a thaw
arriving between "I am parked" and `sigsuspend` would be lost, so `SIGUSR2`
is blocked for the whole handler and arrives pending instead.
`rusty_rtos_port/docs/LEDGER.md` carries the detail and the poison row.

Measured on Linux (WSL2, Ubuntu, glibc, gcc), this cell, all 21 demo files:

| | result |
|---|---|
| 3,000 ticks, one check | **21/21**, `preemptive=true` |
| 30,000 ticks, 3 checks 10,000 apart | **21/21**, 3 runs of 3, 0 stream-buffer over-blocks |

**One compiler flag was needed, and it is upstream's conflict rather than
ours.** `MSVC-MingW/portmacro.h` defines `portYIELD_FROM_ISR( x )` as
`return x`; `MessageBufferAMP.c` calls it from a `static void` handler. MSVC
and clang accept returning a value from a void function with a warning, and
**GCC 14 made it an error**, so the same unmodified file that compiles on
the Windows host cell does not compile on the Linux one. Both files are
upstream's, the macro is upstream's, and the combination is one upstream
never builds — nobody compiles the AMP demo against the MinGW port. The
cell passes `-Wno-error=return-mismatch` and touches no demo source; a demo
*project* supplies build flags exactly as it supplies `FreeRTOSConfig.h`.
