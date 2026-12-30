# PLAN-1544: AACE Pure-Auto C Backend (AA2C) Phase 4 — Collections, Tagged Union Variant, Option/Result, `is` Matching, `for-in` & Bitwise

- **Owner**: AACE / AA2C (`AA2C-04`)
- **Design**: [87-aace-aa2c-architecture.md](../design/87-aace-aa2c-architecture.md)
- **Roadmap**: [v06-aa2c-delivery-roadmap.md](../design/strategy/v06-aa2c-delivery-roadmap.md)

## Goal
Extend pure-Auto `aa2c/` (`aa2c/4 pure-auto-collections`, zero Rust `crates/a2x-c` callbacks) to support the full `Family::Collections` language subset:
1. Dynamic typed `List<T>` (`new`, `len`, `push`, `get`, `set`, `remove`, `insert`, `clear`, `clone`, `free` with element-wise LIFO cleanup and mid-clone fault rollback).
2. Tagged union `Variant` / `Option<T>` / `Result<T, E>` / `enum` (`a2x_var_<Name>` structs, per-arm ctors, `clone`, `free`, `VariantGuard`, `VariantProject`, `is` pattern matching, nested variants, `List<Variant>`, `Option<Variant>`).
3. `for-in` iteration, integer `Cast`, and bitwise ops (`&`, `|`, `^`, `<<`, `>>`), plus `a2x_c_coll_runtime.h` (`A2X_TRAP_LIST_INDEX`, `A2X_TRAP_VARIANT_BRANCH`, `A2X_RT_FAULT_ALLOC`, `A2X_RT_EVENTS`).

## Acceptance Criteria
1. Pure-Auto `aa2c` builds cleanly as a Spark ARM64 static ELF64 via `prepare_aa2c_native` (`aa2c/4 pure-auto-collections`).
2. **20/20** `a2c-hir-collections-926` golden cases (`FIN864A`, `FIN864B`, `L01`..`L07`, `LSTR864`, `N889-*`, `V01`..`V07`) + extended Option/Result/bitwise/trap cases compile with `gcc -std=c11 -O2 -Wall -Werror` and match RA2C (`Family::Collections`) **100%** on stdout/traps.
3. Every owning case passes `A2X_RT_EVENTS=1` zero-leak AND exhaustive `A2X_RT_FAULT_ALLOC=1..N` zero-leak fault injection.
4. Double-emit determinism holds byte-for-byte; Phases 1, 2, 3, and all RA2C unit/regression tests remain 100% green (`cargo test -p ace-a2x-c`).
