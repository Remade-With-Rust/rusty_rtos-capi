# Unsafe inventory — `rusty_rtos-capi`

Every `unsafe` block in this repository, its purpose, its invariant and the
date it was last audited (use-protection-please H-16).

**The published crates have none. The C boundary is made of it**, and it is
outside the workspace: `seam/` and the cells are compiled by their own
manifests, so neither the lint below nor a `cargo geiger` run on the workspace
sees them. The workspace lint is
`unsafe_code = "deny"`; the core crate is `forbid(unsafe_code)`; a WRAP crate
that must open a block does so with `#[allow(unsafe_code)]` on the smallest
possible item and a `// SAFETY:` comment beside it, and adds a row here in the
same commit.

| crate | file:line | purpose | invariant | last audit |
|---|---|---|---|---|
| `rusty_rtos-capi`, `rusty_rtos-capi-core` | — | none | `forbid(unsafe_code)` in the core crate | 2026-09-09 |
| not a crate | `seam/abi.rs`: 46 blocks, 31 `unsafe fn`, 1 `unsafe impl Sync` | the C's pointers read and written; two `transmute`s of a stored address back to the C function it came from; `pvPortMalloc`'s arena | each block's `SAFETY:` comment: what the C promised, NULL checked first, and the arena only under the cell's critical section | counted 2026-12-25, not audited |
| not a crate | `seam/board.rs`: 2 blocks, 2 `unsafe fn`; `seam/demos.rs`: 63 blocks | the board functions the demos call; calls into the C demos | the demos' own headers | counted 2026-12-25, not audited |
| cells | `firmware/mps2-an385-qemu-capi`: 21 blocks, 1 `unsafe fn`, 1 `unsafe impl`; `hosted/capi-host`: 5 blocks, 1 `unsafe impl` | the kernel cell, the task stacks | the port's critical section is held | counted 2026-12-25, not audited |
| tests and benches | `hosted/seam-gate`: 15 blocks, 1 `unsafe fn`, 1 `unsafe impl`; `bench/rv32-ir`: 11 blocks, 2 `unsafe fn`, 1 `unsafe impl` | calling the seam as C does | not shipped | counted 2026-12-25, not audited |

`cargo geiger --all-features` is the measurement for the crates, and a count of
`unsafe {` for the rest; the count in this table may
not rise without a decision-log row in `docs/plans/rusty_rtos-capi.md`.
