# PLAN-768 pilot verification

The ledger in `legacy-map.tsv` has 21 original case IDs and 24 checks.
PLAN-1317 removed AutoVM and the legacy Rust transpiler. PLAN-1336 retains
the original sources, IDs and golden files as read-only references.

## Routine checks

`cargo t case-pilot` runs the original suite through the production runner
and checks the two exact retirement diagnostics. The original report retains
its 24 errors and exit code 2. The controls check discovery against the
ledger and pin each input and oracle through a sorted identity hash.
They also reject missing, extra or skipped ACE successors. These controls
run in `cargo t all` without preparing ACE workers.

## Windows behavior

Run the explicit groups in a prepared worktree with unused output directories.

```powershell
cargo t case-pilot-av case-pilot-a2r --prepare-only --out $prep
cargo t case-pilot-av case-pilot-a2r --run-prepared "$prep/prepared.json" --out $run
```

The checked suite covers 13 AV and 9 A2R checks. For scalar results outside
the worker's i32 channel, the source converts the result or branches on it.
Console probes compare output bytes. The checked JSON null test uses
`parse_strict`, and the bounds test checks the run-stage list-index trap.
A2R compiles and executes generated Rust. Multi-argument printing uses
interpolation, and the project test passes a public connection across
three modules.

The other two checks use the original C ABI Rust blocks. On Windows with
MSVC and pywin32, supply the locked AutoTerm tree, the built libloading
rlib and a fresh output directory.

```powershell
python scripts/verify-pilot-cabi.py --term $term --libloading $rlib --out $out
```

The script checks both original snapshots, validates the 12 wrapper names
per face, links the static library or loads the DLL, checks the non-null
terminal handle and verifies release and process cleanup. It writes
`receipt.json`. Regenerating byte-identical legacy Rust from the old
JSON interface was retired. The current output contracts and the
historical snapshot checks are recorded separately.
