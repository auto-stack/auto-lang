# Source CTE Integration (ac.source.cte.scalar/v1)

Status: active (PLAN-936; supersedes deck-only wiring of the 817 probe)
Producers: `ace-source-cte` (`plan936/source-cte`), the CT lanes of
`compile_scalar_source_product`
Consumers: AV driver/session, native driver, A2X (via `ProductCompile`);
the 817 probe delegates its closure-lane real-AV tail to the shared
service.

## 1. Surface

* The explicit capability `ac.source.cte.scalar/v1` admits the single
  expression demand `#{ expr }` on the `scalar-ct` grammar face (the
  scalar-instances full surface plus the hash atom; front-door key
  `ac-source-front/3`). Without the capability `#` is not lexed and the
  rejection face is unchanged.
* The meta query capability `cte.meta.fields/v1` (default CLOSED) admits
  the protected selectors `ct_field_count(Record)` → i32 and
  `ct_has_field(Record, "literal")` → bool. Selectors are DATA: a bare
  declared record name and a string literal; they are validated at bind,
  evaluated locally against the CURRENT nominal declarations, and become
  REAL AV arguments by structural substitution. Field existence is a
  query result (absent = false), never a bind error. Same-name user
  declarations under the capability are a named conflict; without it the
  names are ordinary.
* Unserved `#{ ... }` binds fully (inner in a CT context; the hash type
  is the inner type) and is rejected by the typecheck walk
  (`source.cte.unserved`) — a hash is never a runtime expression.

## 2. Service (acyclic extraction)

`ace-source-cte` depends on core/lowering/av-core/artifacts/
semantics-contract/source-query ONLY — never on the AV-frontend session,
native, or the comptime probe packages (its manifest asserts this). The
817 closure lane's real-AV tail (lower → MIR/ABC admission → execute)
delegates to the shared service (`CtExecutor`'s cold implementation);
the snapshot lane keeps its 828 frontend probe-side per the plan.

## 3. Execution

* A demand compiles on a CLOSURE-FILTERED program (the owner's
  transitive callee closure + type declarations; every served site
  replaced by its frozen literal and the current site by its substituted
  inner) under NO granted capabilities. The minimal entry is an
  AST-level wrapper (never text synthesis, never a re-parse).
* i32 demands return only I32 AV values; bool demands return Bool or the
  lane-versioned 0/1 projection wrapper's output (any other i32 is
  rejected). Expected class ≠ expression class = typed rejection.
* Counters are trust anchors: `ct_execute` counts only attempts that
  reached the AV (trap/resource/cancel included); hits never execute;
  meta queries are `meta_query`, never AV. The execute-boundary log
  correlates every attempt with its execution key.
* A publication failure AFTER a successful real execution is a
  POST-execution failure (PLAN-1037, F32): the demand fails with
  `cte.freeze/publish` and `av_reached` stays TRUE — `ct_execute` already
  counted the attempt and the execute-boundary log carries its `ok`
  entry, while `ct_freeze_publishes` does not grow and no page is
  written. The next request therefore re-executes (never a phantom hit),
  and only a repaired publication plus a later hit completes the reuse
  loop. A refusal BEFORE the AV (front door, admission, `forbid_av` cold
  miss) keeps `av_reached=false`.

## 4. Keys, freeze and reuse

* The execution key = callee logical + signature/body versions + the
  TRANSITIVE closure versions + canonical args (or the substituted
  expression's canonical hash) + engine/lane/profile. Whole-module
  source hashes, callsite spans and provenance revisions never key.
* Only successful executions mint envelopes (`ac936/ct-exec/v1`, layer
  S936, producer `plan936/source-cte`, no source-level fingerprint);
  the sink refuses pages its own codec would reject (write-path
  admission). Use-binding data (owner/site/expectation) never enters
  the cached page.
* Checked-child transitivity: an inner CT value (or a template body
  edit) changes the substituted instance body's structural version,
  which re-keys the outer demand — a source-hash-only cache mis-hits.

## 5. Root discipline

One root operation shares one cumulative budget (10s total; each AV
call min(2s, remaining); no demand resets it; exhaustion = resource
state, nothing published). Query cycles close over (owner, span) node
identity and are rejected with the named chain; plain recursion is not
a cycle. Explicit hashes are demands wherever they appear (nested in a
hash expression or in any CT-closure callee body) — an un-taken runtime
trap inside a single hash stays latent (the AV's control flow decides).
Argument values are traversed uniformly (PLAN-1037, F26): `Pos`,
`MovePos` and `Named` arguments carry the same value subtree, so
discovery, the callee closure, meta selectors, substitution, site lookup
and product backfill reach a `#{ ... }` in ANY argument position under
the same source order, capability and key rules. A named argument's
LABEL and VALUE are part of its demand identity: pages frozen for
`f(x: 3)` never answer `f(x: 4)` or `f(y: 3)`-style relabellings, while
two identical named demands still share one frozen page (F-1037-R1). A
hash that no lane served remains a
named rejection (`source.cte.unserved` at the typecheck walk, or the
capability/`source.cte.bind` refusal without the CT capability); it is
never silently compiled.

## 6. Actual A2X worker entry (PLAN-958)

The `a2x-worker` scalar `daily-emit`, `daily-emit-c`, `certify`, and
`certify-c` operations dispatch to `compile_scalar_ct` when the request
grants `ac.source.cte.scalar/v1`. Their common scalar helper owns one
cold `CtService<MemoryEnvelopeSink>` per operation, then passes that
product's Checked HIR, input hash and atom text to the original emitter.
Ordinary scalar requests use the source-query fact entry. An ungranted
`#` remains a front-door diagnostic; it cannot reach target compilation.

The actual CLI regression covers sum42/body-edited sum43, boollit's
program result 7, field-count 2/3 producing 42/43, choose42 and pick40.
Rust/C daily emission is compiler-spawn-free. Explicit certification
compiles actual and independent references separately; the regression
also executes both newly materialized executables through the owned
process facility and compares raw bytes with each hand oracle. This cold
worker contract does not establish warm CT reuse or public restore pages.

## meta 能力先校验与请求 deadline 计数（PLAN-941，SD-11/SD-16）

- source-CT 当前请求的 meta 能力/保护名在任何执行、命中或发布前按同一权威语义校验：
  冷缺 cap 与暖撤 cap 早拒；旧合法 product/缓存不破坏且再授 cap 真实 hit；无 meta cap
  的普通同名函数正常。（F-941-08；AC-02/03/07/17）
- 请求累计 deadline 可在前端阶段耗尽：`ct_execute` 只计到达 AV 的尝试（AV 前耗尽恒 0），
  资源态分态与不发布不变；计数断言按 `av_execute` 阶段事实双向核对。（F-941-07；
  AC-22）

## 分支筛选、同服务恢复与源码定位合同（PLAN-1365，SD-02）

- **装配选择先于 CT 服务**：`#if` / `#is` / `#for` 在 `parse_front` / `assemble_standalone_auto`
  阶段按当前目标事实裁减未选分支。仅出现在未选分支内的 `#{ ... }`（即便调用带 `print`
  等运行时 IO 的函数）既不进入 CT 需求表，也不在入口运行时产生副作用；翻转目标条件选中该
  分支时，在同一编译流程内于 `prepare_auto_ct` 阶段被 `cte.capability/denied` 拒绝，程序
  入口不执行。
- **能力撤销与同服务 A→B→C→D→E 恢复不串态**：`prepare_auto_ct` 对每次重新解析后的未替换
  `Program` 独立执行能力准入（缺 `ac.source.cte.scalar/v1` 时于 `Stage::Bind` 报
  `source.cte.capability`，`ct_execute`/`ct_freeze_publishes` 零增量），不破坏既有已冻结页
  面；恢复能力后可合法命中或重算；单处常量或被调修改改变求值键并产生新常量；任何失败请求
  （`cte.capability/denied`、`cte.resource/Frames`、`cte.type/value-domain`）均不发布页且不
  污染同一 `CtService` 的后续重试。
- **内部阶段、公共探针阶段与 UTF-8 源区间映射**：`prepare_auto_ct` 及装配选择诊断的内部
  stage 为 `Stage::Bind`（AV worker JSON `"stage": "bind"`），公共语言探针将其投影为
  `stage: "resolve"`；两者语义等价但不混淆原始断言词表。诊断 `span` 为原始 UTF-8 source
  的字节区间，随前置空行与多字节注释后移仍准确指向对应的 `#{ ... }` 需求、装配指令或目标
  事实记号。

<a id="plan-1478-ct-authority-and-query-facts"></a>
## 查询事实消费、五阶段现行授权与冻结页重验（PLAN-1478，SD-01）

- **只读查询事实准入（`crates/source-cte/src/{product,service}.rs`）**：`CtQueryFacts::from_query_response` 仅接受来自 PLAN-1477 查询服务且 `grants_execution_permit == false`、`ct_executed == false`、`outcome == Facts` 的版本化只读事实，校验闭包签名/函数体摘要与依赖轴并入执行键，支持 `compile_scalar_ct_with_query_facts` 与 `prepare_auto_ct_with_query_facts`。
- **五阶段现行授权校验（`CtAuthorityVerifier` / `RevocableCtAuthority`）**：在 `Schedule`、`CacheProbe`、`CacheHitConsume`、`AvExecute`、`FreezePublish` 五个阶段分别重核现行权限与 `CtAllowedEffects`（`external_host_io == false`）。撤权期间禁止探测缓存（`0` 探测/`0` `r_window` 读取）亦禁止消费旧缓存命中（`0` 过期授权命中）；取消、过期或发布前撤权绝不写入可复用冻结页；`verify_frozen_type` / `CtEnvelopeSink::probe_typed` 在读写两端复核冻结页类型，防止错型页绕过。
- **阶段与执行器双重隔离**：运行期获准的 `print(42)` 产生真实宿主派发与输出 `"42"`；未授权 CT（直接调用、经 helper 间接调用或经回调转交运行期许可）在前端（`Stage::Bind` / `cte.capability/denied`）与执行器（`run_entry_on_av`、`CtService` 与 Spark `ace-aac-bridge` `bridge.capability` / `bridge.foreign-domain`）双层均保证外部调用严格为 0，且纯标量 CT（`sum(20,22)->42`、`invoke_ct->I32(42)`）与 PLAN-1472 原生外部正控保持通过。
