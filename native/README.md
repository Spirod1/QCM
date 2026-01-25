# Native hot-paths (C + ASM)

This directory provides minimal, auditable primitives used on the server hot-paths.

Rules (CDC):
- No business logic, no scoring, no auth decisions here.
- C provides strict, allocation-free primitives called via stable ABI (FFI).
- ASM is limited to micro-routines only (x86_64), with portable fallback.
