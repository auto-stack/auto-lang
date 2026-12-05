# PLAN-1142 Independent Review — r7 (2026-12-04)

- **Plan**: `docs/plans/archive/1142-aac-cl-compiler-implementation-and-hir-verification.md` (plan_revision 7, status `executing`)
- **Scope**: the six commits `9d170a2804..3ce8c54675` on `plan-1142-dev` (slices 1–6 of the 2026-12-04 continuation: `c1ac96544d`, `aafce54b1d`, `112141b957`, `c62264568b`, `64e2e22bd3`, `3ce8c54675`), the recorded plan-1142 evidence under `D:/autostack/plan-artifacts/plan-1142/`, and §7 AC-01..AC-06 / §8 T-01..T-12 against their own criteria (including §0 r5 items 1–4 and r6 items 1–3 for T-03/T-04/T-05).
- **Reviewer**: Independent Plan Reviewer (separate agent context; did not write this code). Limits: read-only on implementation; no formatter/`cargo fix`; the only repo file written is this review (uncommitted); scratch outputs confined to `D:/autostack/plan-artifacts/plan-1142/review-r7/`. Reviewer did not independently re-run: dense-1x/2x ABC→PE chains, the 19 cell/rel/div/txt PE probes, `gen-next` at 4200 s, or the full 7-group fixed union — those are judged from recorded receipts plus targeted spot checks (hashes, manifests, row ledgers), noted per item.
- **File-location note**: the coordinator suggested `docs/reviews/PLAN-1142-review-r7.md`; the repo's existing convention is `docs/plans/reports/<plan>-review-r<N>.md` (e.g. `738-review-r7.md`, `751-review-r2.md`), so this review follows that convention.

## 1. Baseline identities (all verified)

| Item | Required | Measured |
|---|---|---|
| Branch | `plan-1142-dev` | `plan-1142-dev` |
| HEAD | `3ce8c54675` | `3ce8c546753a68d3aec3a5377bdb822a240a320f` |
| Base / merge-base | `9d170a2804` | `9d170a2804` (merge-base confirmed) |
| Working tree | clean | `git status -s` = 0 entries |
| Commits base..HEAD | exactly six | exactly the six listed above, correct order/messages |
| Suite identity | `78c26d5e…` | fresh run `78c26d5ecacf9dfb…` = recorded `cl-s20` receipt |
| Prep freshness | tooling refuses stale | fresh matrix run used `prep/gen1-s20` with compile blake3 `b629494e8d487af3…` and driver blake3 `6288ed43c6d42677…` — **byte-identical** to the recorded `cl-s20` receipt's `tool_identity`. Fingerprint checks passed (no "source fingerprint differs"/stale refusal). |
| `native-plain-s17` vs last commit | judge | **Acceptable, verified**: last commit touches only `aac/hir/core_hir.at`; symbol scan of the plain aac1046 driver's `generated/generated.rs` finds **0** `core_hir` occurrences (the semantic driver has 2,116). `core_hir.at` is not in the plain driver's source set. |
| master state | note | master (`9596c49114`) is **91 commits ahead** of base `9d170a2804`; a merge/rebase of master into `plan-1142-dev` will be required before final merge (precedent: the two merges recorded under T-10 on 12-01). |
| Runtime libs | exist | `experimental/ace/target/runtime-dev/{ace_collections_runtime,ac_text_runtime}.lib` present (mtime Dec 4 12:13 — externally rebuilt again today; see debt item 7). |
| Machine load during review | record | 10–17 concurrent `cargo`/`rustc` processes from other sessions throughout; all timings below are under this load. |

## 2. Measured checks (this reviewer's own runs at HEAD)

### 2.1 CL 625-case matrix reproduction (headline number)

- Command: `gen1_cl_matrix_replay --ignored --exact` with `AAC1054_CL_SUITE`, fresh `AAC1054_CL_OUT`, `AAC1053_GEN1_DIR=prep/gen1-s20`, `AAC1047_NATIVE_DIR=prep/native-s20`, runtime libs exported.
- Result: **exit 101, test FAILED fail-closed**: `no unowned adapter error is admissible: 22 row(s)`. Row ledger: **181 PASS / 17 FAIL / 404 named_gap / 22 adapter_error / 1 no_paired_av_check** over 625 rows. Wall: test finished **562.14 s** (total 563.4 s incl. build) vs recorded `cl-s20` wall **288.6 s** — the machine carried 10–14 concurrent rustc/cargo processes from other sessions during my run.
- **All 22 adapter_error rows are `exec deadline exceeded after ~10 s` (one 8 s)** gen1-worker wall-gate trips; the affected set is **exactly the set of rows that PASS in the reference receipt** — no row changed status in any other direction.
- Row-by-row comparison against recorded `cl-s20` after excluding those 22 rows: **0 differences** (status, phase, code all equal). PASS-set difference: reference PASS \ my PASS = the 22 wall-gated rows; my PASS \ reference PASS = ∅.
- **Conclusion**: the headline `203 PASS / 17 FAIL / 404 named_gap / 0 adapter_error` is **confirmed** — 181 PASS measured directly, plus 22 rows whose only failure in my run is the documented wall gate under extreme load (same family as D-1141-01). The matrix tool's fail-closed behavior (exit 101 rather than silently counting these) is itself correct and was exercised.

### 2.2 Serial suites replayed at HEAD (same prepared driver `native-s20`)

| Suite | Recorded at s20 | My replay (loaded machine) |
|---|---|---|
| `semantic_conformance` `--test-threads=2` | 77/78 at s20 (1 wall-gate red) | **78/78 PASS, 54.66 s** (total 56.7 s incl. warm build) |
| `aac1050_mir` `--test-threads=1` | 67/69 at s20 (2 wall-gate reds, one flaky 5 s descriptor gate) | **69/69 PASS, 63.40 s** (total 64.1 s) |

Both fully green under load at reduced parallelism — direct support for the plan's load-attribution of the s20 regression reds, and for judging the fixed-group syntax reds as load rather than code.

### 2.3 Recorded fixed-group union (`fixed-s20-run`, HEAD)

- `results.json`: `gate_passed: false`. Per group: `ace-aac-syntax` **FAIL** (53 executed, 33 passed / 20 failed — all 20 are `aac1046_*` wall-gate reds at 9.8–18.9 s under the group's default 20-way parallelism), `ace-aac-gen1` **FAIL** (23/24; `gen1_corpus_sweep_ac_native_probes` 11.39 s > 10 s gate — reproduced verbatim in `fixed-s20-run.log`), `ace-aac-bridge` PASS (11), `ace-aac` PASS (26), `ace-aac-host` PASS (22), `ace-aac-incremental` PASS (20), `case-aac-gen1-language-parity` PASS (29 checks). `source_state` = `prepared_source_state` = `6714e7b1…` (prepared and run at the same tree state).
- The plan's claim of 53/53 twice at `--test-threads=2` (28.06 s / 32.54 s) is recorded in the plan (T-10 片六 entry); my own independent `--test-threads=2` conformance replay (78/78 under load) makes the parallelism attribution credible, but **the union has not had a quiet-machine green run at HEAD** — `gate_passed=false` stands as a pending closeout gate, not a pass.

## 3. AC evidence map (§7)

| AC | Plan claim | Review finding |
|---|---|---|
| AC-01 (work, partial) | dense-1x/2x ABC→PE done; 4× step-limited; original-identity gap retained | **Consistent with records**: receipts with SHA-256 for dense ABC/PE exits 16996/34001 are in the plan; `D-1142-13` (4× code collision) closed by master fix, plan updated. **Caveat**: the dense-1x/2x sample files, dense ABCs and `tools/gen_dense.py` are **no longer on disk** in plan-artifacts (`samples/` retains only `dense-4x.at`; `tools/` is empty). Recorded hashes are the only identity evidence; re-verification requires regenerating the generator+samples. Scale debt (D-1142-01/02 remainder) stays open — correctly kept open. |
| AC-02 (work, partial) | print surface + value shapes; named residuals | **Verified via matrix + probes**: print(bool) compiles to MIR/ABC at HEAD (probe, 1,588 B ABC) and the 1122/1091 families PASS end-to-end in my reproduced matrix; borrow family rows PASS (`return-local-view`, `mut-alias-rejected`); residual families (hir.unsupported ≈52, entry 1, native 2) match the ledger. Accurate. |
| AC-03 (not updated) | "模板、闭包、泛型和 CT required 行及错误反控通过" | **NOT met as written, and §7 not marked partial** (finding F-4). Captures, indirect calls, spec witness, CT expansion (1091 21/21 PASS — verified in my matrix) are real deliveries, but: `pending-work/templates` = 26 rows, `instances` = 13 rows, `pending-work/compile-time` = 1 row still `named_gap` at HEAD; member-position template methods (`Math.scale<int,2>`) deliberately deferred; `av.parity.1088.dispatch-false-assert` still FAIL. §7 AC-03 must be flipped to partial with this list before merge. |
| AC-04 | r7-ruled move to successor plan | **Approved move (r7), boundary verified**: no `try/catch/finally/yield/task/await` instructions in `aac/mir/base_ir.at`/`base_abc.at` (word-boundary grep = 0); `gen1-worker.rs:753` `external_provider: None`; no `NativeScheduler` routing. The 4 runtime-dependent FAILs (1087/1096/1088.dispatch/010_propagate_err), 96 effects + 72 foreign named_gap rows are correctly excluded from acceptance. Not a gap. |
| AC-05 (review) | this document | This review; findings and gates below. |
| AC-06 (merge) | identity + HIR debt + handoff | Pending. Master 91 commits ahead; SD deposit (§6 below) and frontmatter bookkeeping (F-4) required at merge. |

## 4. Task evidence map (§8) — status of the `[~]` tasks against their own criteria

| Task | Criteria (as written) | Verdict |
|---|---|---|
| T-01 `[x]` | 1141/1068/1054 reconciliation | Met; baseline receipts and gap attribution recorded with hashes; `0 adapter_error` maintained throughout. Verified via receipts. |
| T-02 `[x]` | restore dense/full-tree inputs | Met with the honestly-recorded identity gap (original unrecoverable; independent same-shape sample delivered). Sample files for 1x/2x since removed from artifacts (see AC-01 caveat). |
| T-03 `[~]` | r5 items 1–4 + gen-next/1050 MIR | **Substantially advanced, honestly open.** r5-1 bridge budget tiers: implemented with unit test; short-outer-deadline + cancel covered by the 片一 bridge test (`native_objects_respects_short_outer_deadline_and_cancellation`, 0.34 s — present in diff); boundary tiers 48/150 s remain extrapolation-only (plan says so). r5-2 parser admission: fixed (arena pre-reservation), 2× into semantics + ABC + PE recorded; 4× still step-limited, honestly open. r5-3 dense/1050: done and recorded; **gen-next Boot PASS recorded at explicit 4200 s** (`gen2-s17.log` verified: `boot-exit=177196742`, `compile_ms=3320744`, ABC 671,531 B, objects=158, `GENNEXT_EXIT=0`; manifest hashes present) — but the **900 s default budget was not met on this machine** (r7 ruling: keep 900 s default; ruling pending along 1068 r18). T-03 stays `[~]` — correct. |
| T-04 `[~]` | pipe, array/slice/index, match, global init | **Partially met, honestly open**: arrays/index/global cells/match-arms delivered with PE evidence; the r5/r6 five cell-verification items are complete with native runtime evidence (release via PLAN-919 lifecycle events — plan §8 record; I did not re-run probes). Remaining: slices (`s[0..5]` type.unresolved), borrow-row tail-value channel (awaiting user ruling), owned-text cell, text/list tail values — all named (D-1142-12/14). `[~]` correct. |
| T-05 `[~]` | reborrow, move, `?T`/`!T`, widths/floats | **Partially met, honestly open**: move params lowering, `mir.use-after-move`, `mir.ownership-required`, `mir.borrow-escape`, `verify.mut-conflict`, option/result propagation in functions — all verified by my probes and matrix rows. Remaining: script-level uncaught-error face (010_propagate_err FAIL, moved to runtime plan), f32 payload arms, `1122` float/guard remnants. `[~]` correct. |
| T-06 `[~]` | captures, indirect calls, template params, instantiation, constraints | **Partially met**: captures (5-point sub-stage landed, AV re-read 42×3), lambda lowering, cross-module + multi-round generics, spec witness, diagnostics alignment — delivered. **Unmet remainder**: member-position template methods deferred (`aac.pending-work/templates` 26 rows), `instances` 13 rows, `dispatch-false-assert` FAIL, `field-query-uses-generic-instance`. `[~]` correct; criteria as written not fully met (see verdict). |
| T-07 `[~]` | static branches, loops, macros, annotations, expansion, budget | **Largely met**: 1091 comptime family **21/21 PASS** (verified in my matrix); `#if`/`#is`/`#for`/macro sugar/`#in sys`/`eprint`/target attributes/frame budget delivered across slices. **Unmet remainder**: `field-query-uses-generic-instance` (T-06 dependency), `cte-and-ordinary-library` (`hir.unsupported` on list HOF lowering), `test-attribute-source` (`bind.unresolved`), `with-constraint-spelling`/`with-unconstrained-type-parameter` (`type.unresolved`). `[~]` correct. |
| T-08/T-09 `[→]` | r7: moved to successor plan | Approved move; handover boundary verified accurate (§3 AC-04). Not a gap. |
| T-10 `[~]` | merge evidence, handover to 1068/1143 | Ongoing: both 12-01 merges re-verified with row-identical matrices; r7 handover note recorded. Fixed-group union still red-on-gates (pending). `[~]` correct. |
| T-11 | (missing) | **T-11 has no task header in §8** — only referenced as T-12's prerequisite ("前置 T-11") and the review-stage text is embedded inside T-10's section ("owner_stage: review…AC-05", plan line ~230). Plan-hygiene finding (F-4). |
| T-12 `[ ]` | merge/archive | Pending; correctly unchecked. |

The plan's own "未闭 / 未验证" list was checked item by item and is **accurate**; items NOT previously listed that this review adds are in §7 (findings F-2 refinement, F-3 new, plus the artifact-hygiene caveats).

## 5. Frozen-assertion audit (plan §8 片一–片六 list) — all five verified oracle-backed, none loosens judging

1. `aac1050_mir.rs:116` `fn main`+script-tail → `source.module-duplicate-declaration`: oracle-backed (3 probe occurrences in corpus). My serial replay 69/69 including this assertion.
2. `aac1050_mir.rs:1506` moved-read `mir.uninitialized` → `mir.use-after-move`: matches the new moved-bit analysis (`verify_base.at:692`); corpus has 2 probe occurrences expecting the new code; the assertion still requires an ERROR (tightened semantics, not looser).
3. `semantic_conformance.rs:347/388/1757`: `type.match-exhaustive`→`source.pattern-nonexhaustive`, `type.pattern`→`source.pattern-duplicate`, `type.argument`→`source.inference` — each backed by corpus probes (6/3/6 occurrences respectively); `patterns.at` implements the new codes (-101) at the same detection sites (diff inspected: same condition, renamed code + stage + message).
4. `ac_gen1.rs` judge: `stated_diagnostic` trust list extended (`verify.`/`mir.`/`type-arity-mismatch`) and `stage_for_code` gains `verify.`→Verify. **Not a loosening**: the trust list only enables reading the report's *self-stated* stage/message; `judge_refusal_row` still compares stated stage+code+message against the oracle and FAILs on any mismatch ("矛盾即 FAIL" verified in code, `ac_gen1.rs:1287-1350`); a code match without a stage still lands in named-gap, never PASS. Unit tests for the new trust entries are present in the diff.
5. `gen1.rs`: sweep `expected_blocked` emptied (owned-transfer now runs to real PE — verified: row PASS, phase run, channel value, exit 42 oracle) — this **tightens** the sweep; and the negative-control `bind.immutable` → `verify.immutable-write` matches corpus oracle `av.parity.1145.immutable-write-named-rejection` (PASS in my matrix).

## 6. Counterexamples (run by this reviewer at HEAD via `prep/native-s20/aac1047-driver.exe`; outputs verbatim)

| # | Probe | Expected | Actual driver output | Verdict |
|---|---|---|---|---|
| a | non-`mut` method writes `self.n` (`fn bump() { self.n = self.n + 2 }`) | refused `verify.immutable-write` | `ERROR verify.immutable-write 0 31..35 verify a let binding cannot be assigned` | correct |
| a2 | `mut fn` called on `let` receiver (corpus `1086.method-readonly-receiver` source) | `error:verify:verify.immutable-write` | `ERROR verify.immutable-write 0 90..91 verify a let binding cannot be assigned` | correct (row PASS in matrix) |
| b | `mut fn next() int { self.count = self.count - 1; return self.count }` | must lower (HIR verify + MIR) | HIR: full HIR text, no ERROR; MIR: `MIR aac.base-mir/1 520` + 520 B ABC | correct (HEAD commit's headline behavior works) |
| c1 | `self.xs[0] = 5` through self field | still refused | HIR: `ERROR hir.unsupported 0 44..58` | confirmed refused (as plan states) |
| c2 | `self = Counter(0)` whole assignment | still refused | stdout `trap:ListIndex`, driver exit 0, **no ERROR line, no output file** | refused but **uncleanly** — internal VM trap instead of a named diagnostic (finding F-3) |
| c3 | lambda capturing `self` (`(y int) => self.n + y` in `mut fn`) | still refused | typecheck: `ERROR type.unresolved 0 61..82` (span = the lambda) | confirmed refused |
| d | two `+` slots, DIFFERENT right operand types (`rhs float` / `rhs int`) | must NOT be `source.operator-ambiguous` | not ambiguous; proceeds to HIR: `ERROR hir.unsupported 0 24..126` | correct (the corpus `two-definitions-of-one-slot` row PASSes because `type Scalar = float` collapses to the same type — genuinely ambiguous; distinct types do not trip it) |
| e | `a + b` positive operator overload | stops at `hir.unsupported` | `ERROR hir.unsupported 0 24..105` | confirmed (forward path unimplemented, as declared) |
| f | `print(true)` / `print(false)` | still runs | compiles to MIR + 1,588 B ABC at HEAD; end-to-end stdout covered by matrix rows (1122/1091 families PASS) | correct |
| g1 | `consume(b.move)` on owned-field-less record | `mir.ownership-required` | HIR clean; MIR: `ERROR mir.ownership-required 0 0..74` | correct |
| g2 | `let b = a.move; return a.len()` | `mir.use-after-move` | HIR clean; MIR: `ERROR mir.use-after-move 0 0..74` | correct |
| h | view-then-move-then-read **in a function body** (`let s=…clone(); let v=s.view; let t=s.move; return v.len()`) | plan said scan unproven | `ERROR mir.mut-conflict 0 93..94 verify cannot move a binding while a view borrowed from it is still live` | **scan IS effective in function bodies** (new evidence, F-2) |
| h2 | exact `str_slice_mixed` script-top-level shape | oracle `verify:mir.mut-conflict` | `ERROR hir.unsupported 0 46..47` (span = script tail expression `v`) | scan does not fire at script top level — confirms the plan's diagnosis and **narrows the root cause**: the HIR-stage refusal of the script-tail read precedes any mut-conflict report; the pre-pass walk (`typecheck.at:2257-2309`) only inspects binding statements whose value positions carry `.view`, and module-cell-promoted script bindings are not reached |

## 7. Findings

- **F-1 (matrix reproduction)**: confirmed with the 22-row wall-gate caveat under extreme machine load (§2.1). No action needed beyond the already-planned quiet-machine closeout runs.
- **F-2 (unproven scan — refined, criterion: plan §8 片五 未闭 (a))**: the plan records the `validate` pre-pass view/move scan (`experimental/ace/aac/semantics/typecheck.at:2257-2309`) as having "no case demonstrating it works". My probe (h) shows it **does** work in function bodies (`mir.mut-conflict` with the full oracle message); probe (h2) shows it does not fire for the script-top-level `str_slice_mixed` shape, where the failure is instead the HIR refusal of the script-tail read at span 46..47. Minimal follow-up: update the plan/debt wording from "root cause unknown" to this two-sided statement; closing the row itself remains 1143 scope (script-tail shape).
- **F-3 (unclean refusal, new)**: `self = Counter(0)` (whole-object self assignment) produces an internal `trap:ListIndex` with driver exit 0 and no `ERROR` line, rather than a named diagnostic. No corpus row covers it (no matrix impact), but a future corpus row or fuzzer input would surface it as `adapter_error`/`gen1.refusal`. Minimal follow-up: either emit a named resolve/verify code at the binder (where `self_ref()` is already special-cased, `binding.at` `target = self_ref()`) or register a debt entry naming the input shape.
- **F-4 (plan bookkeeping)**: (i) §7 AC-03 is not marked partial although its as-written criterion is not met (26 templates + 13 instances + 1 compile-time named_gap rows; `dispatch-false-assert` FAIL) — must be flipped before merge; (ii) T-11 has no §8 task header (only a dangling "前置 T-11" in T-12 and an embedded review block in T-10's section); (iii) `current_step: 4` in frontmatter is stale (work is far past step 4). All documentation-only fixes.
- **F-5 (fixed-group gate)**: `gate_passed=false` is real and must not be recorded as a pass. Attribution is credible (my 78/78 at threads=2 and 69/69 serial under the same load), but the union has not had a quiet-machine green run at HEAD — pending closeout gate.
- **F-6 (artifact hygiene)**: dense-1x/2x samples, dense ABCs, and the entire `plan-artifacts/plan-1142/tools/` directory (incl. `gen_dense.py`, receipt-compare tools) are gone while the plan is still executing; also `target/runtime-dev/*.lib` was externally rebuilt again today (12:13) and the worker's error text still conflates "not absolute" with "missing" (noted in plan 片五 Boot record). Recorded hashes keep the receipts verifiable; regeneration tooling for dense samples does not currently exist on disk.
- **F-7 (17 FAIL rows)**: all 17 verified consistent with the plan's accounting (4 runtime-dependent / 6 object-nil / 2 global-move / 2 run-trap / 1 generic-enum / 1 ops.methods parse classification / 1 str_slice_mixed). Each carries a stage+code mismatch against the oracle — no masked failures among them.
- **F-8 (diagnostic position drift, acknowledged by plan)**: `legacy.99_plan231.001–005` now stop at `source.array-lit-empty`/`type.condition`/`type.argument`; the plan marks these "未逐行核对" — verified still accurate (checked against my reproduced ledger).

## 8. Spec deltas SD-01..SD-03 — what should actually be deposited at merge

Current canonical specs (`aac-complete-semantics.md` 29 lines, `aac-instantiation-and-cte.md` 44 lines, `aac-certification.md` 25 lines) contain **none** of the delivered codes/contracts (grep = 0 for all new codes). Recommended deposit (no files written by this review):

- **SD-01 → `aac-complete-semantics.md`** (op: revise per measurement):
  - `verify.immutable-write` — for `let`-binding writes and for calling a `mut fn` on an immutable receiver (message "a let binding cannot be assigned"); supersedes the previous resolve-stage `bind.immutable` on this path (oracle `av.parity.1145.immutable-write-named-rejection`).
  - `verify.mut-conflict` — MOVE while a view borrowed from the binding is live (message "cannot move a binding while a view borrowed from it is still live"); currently effective in function bodies only (script-top-level shape refused earlier at HIR).
  - `mir.use-after-move` (-100) vs `mir.uninitialized` — moved-bit matrix propagated over the CFG in `aac/mir/verify_base.at`; reconcile with the existing §2 `resource.use-after-move` clause (the semantics-layer audit and the MIR-verify check now coexist; state which owns which face).
  - `mir.ownership-required` (-102) — MOVE of an owned-field-less plain record is refused ("ownership transfer is for owned data"); list/option/result/enum/closure exempt (`verify_base.at:436`).
  - `mir.borrow-escape` — returning a view rooted in a frame-local owned text/list ("rooted at this frame", oracle message-contains).
  - `source.view-escape` — list-indexed record reads carrying owned fields (and `var`-bound view fields).
  - `mut fn` receiver semantics: binder maps explicit `self` to a `self_ref` marker (-220); HIR lowers explicit `self` reads and `self.field` writes to the synthetic self local (`count*15+owner`, same slot as `.member` sugar); mutability gated at binding time; static-method/owner guards (`core_hir.at:1527,2142`).
  - `move` parameters lower as owned locals; script bare `.?` → resolve `source.propagate-incompatible`; `print(bool)` lowers to synthetic `true`/`false` text constants; object-literal `source.object-key`/`source.object-duplicate`; `ext` operator-method negative diagnostics (`source.operator-method`, `-unbound`, `-ambiguous` with alias-collapsing semantics, `bind.duplicate` no longer fires for distinct right-operand slots).
  - Boundary note: positive operator-overload call path (`a + b` on records) NOT implemented — stops `hir.unsupported` (moved to successor plan with T-09).
- **SD-02 → `aac-instantiation-and-cte.md`**: cross-module instantiation (instance text written back to the defining module with `pub`, call-site module prefixing, stale-import blanking), multi-round expansion (≤3), `Str`/`List<T>` type codes, `typed-ctor`/`.clone()`/`List<T>.new`/nested-template argument inference, const-args form (`twice <2>(21)`), parameter-position type-argument matching, in-template direct recursion, `source.inference` for unconstrained params, `type-arity-mismatch`, `source.undefined` for unknown parameterized types, spec-witness resolve checks (`source.instances-bound` -96, spec-mismatch -97, `ambiguous-candidates` -76); CT: caps pipeline into the compiler (`AAC1147_CAPS`), `#if`/`#is`/`#for`/macro-sugar expansion, `#{…}` scalar folding incl. single-return calls (depth 512), `ct_field_count`/`ct_has_field` under meta capability, `cte.resource/Frames` budget, `eprint` log macros, `#in sys` projection; **boundary**: member-position explicit instance applications remain `aac.pending-work` (deferred).
- **SD-03 → `aac-certification.md`**: gen-next full-tree S single-package Boot capability — PASS at explicit 4200 s budget (`boot-exit=177196742`, ABC 671,531 B, objects=158); default 900 s not met on the reference machine as of 12-04 (`compile_ms=3,320,744` vs 1068's same-day 1,579,483 — machine slowness noted, no code-side attribution) — record as an observation pending the 1068 r18 ruling; bridge object-generation budget tiers by ABC size (5/15/48/150 s, hard cap, caller-deadline-capped) with the short-outer-deadline + cancel test; dense-1x/2x ABC→PE exits 16996/34001 with independent AV read-back; dense-4× still parser-step-limited.
- `supersedes_spec_components`: keep `[aac-complete-semantics.md, aac-instantiation-and-cte.md, aac-certification.md]`. `new_spec_components`: recommend **none new** — the operator-method diagnostics belong in SD-01, the instance boundaries in SD-02. `touched_goals`: keep `[GOAL-002]`.

## 9. Debt candidates for `KNOWN-DEBT-AND-RISKS.md`

1. View/move conflict scan: proven in function bodies, unreachable for the script-top-level `str_slice_mixed` shape (HIR refuses the script-tail read first) — refine the existing wording ("root cause unknown" → two-sided statement above); row remains FAIL/1143 scope.
2. `self = …` whole assignment → internal `trap:ListIndex` without a named diagnostic (F-3; new).
3. `ops.methods.1136.declared-on-a-builtin` parse-stage classification (`source.syntax` vs oracle `source.unsupported`) — existing FAIL.
4. Positive operator-overload call path moved to the successor plan together with T-09 (r7) — record the cross-reference.
5. gen-next default 900 s budget vs measured 3,320,744 ms on the reference machine (12-04) — decision pending along 1068 r18; re-measure on a quiet machine before any conclusion about code cost.
6. `runtime-dev` *.lib directory externally rebuilt twice in-day; worker error message conflates "non-absolute" and "missing" — environment fragility + message fix candidate.
7. Wall-gate flakiness (D-1141-01): this review independently reproduced 22 ten-second-gate trips in one matrix run and full-green serial/threads=2 replays — strengthen the case that closeout fixed-group runs must be single-instance/quiet-machine.
8. Remaining `self` forms: `self.xs[i]=v` (HIR), lambda capture of `self` (typecheck `type.unresolved` — could carry a more precise code), implicit `.n = v` writes — all refused, none lowered.
9. plan231.001–005 and other forward-shifted named_gap rows not individually confirmed as the "next real gap" (plan already flags; carry into 1143 intake).
10. Dense sample/generator absence (F-6): regeneration tooling must be restored or re-created before any dense re-verification.

## 10. Pending closeout gates (must clear before final pass / merge)

1. Fixed-group union green run at HEAD on a quiet machine (currently `gate_passed=false`; `ace-aac-syntax` 20-way parallel reds and the `gen1_corpus_sweep` 10 s gate).
2. Merge master (91 commits ahead of base) into `plan-1142-dev` and re-run the matrix + serial suites at the merge state (precedent: T-10's two merges).
3. §7 AC-03 flip to partial; T-11 header restoration; `current_step` refresh (F-4) — documentation-only.
4. SD-01..03 deposit at merge (§8 above).
5. 1143 intake: 17 FAIL + 404 named_gap rows and the r7-moved T-08/T-09 required lines (168 rows) are explicitly NOT 1142 pass items.

## 11. Verdict

**`pass` (phase)** — review_scope: slices 1–6 (`9d170a2804..3ce8c54675`) of PLAN-1142 r7, i.e. the 2026-12-04 continuation work plus its recorded evidence.

Basis: the six commits are clean, focused and honestly booked; the headline matrix (203/17/404/0) reproduced exactly modulo 22 load-induced wall-gate rows that fail closed and correspond one-to-one to reference PASS rows; all five frozen-assertion changes are oracle-backed tightenings or neutral re-targets, none loosens judging; the judge extension still FAILs on any stage/code/message mismatch; counterexamples (a)–(g) all behave as the plan claims; the T-08/T-09 handover boundary is verified accurate; the serial suites are fully green in my replays.

It is **not** a final pass: T-03..T-07 remain `[~]` with named unmet remainder (26 template rows, 13 instance rows, compile-time stragglers, slices/channel gaps, gen-next default budget), AC-03 as written is unmet, the fixed-group union is `gate_passed=false` pending a quiet-machine run, master must be merged, and the SD deposit has not happened. Per the phase discipline (no final pass on partial work), these stay open as §10 gates; none of them blocks accepting this phase as delivered.
