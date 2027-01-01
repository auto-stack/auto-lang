# auto-ac MIR-native 单元缓存/链接/周转（PLAN-818）

> **PLAN-858 开发期周转口径**：ACE 有效样本按升序取第 `N-floor(N/10)` 项（从 1 开始）为 P90，硬门为 P90≤2000ms；正式样本数不减少，10 项最多 1 项超过 2000ms，等值通过。缺失、非法或错误结果不得计入绿；保留各路径原有零值准入、真实窗口、结构与资源断言。P95/P99 作为诊断与历史数据保留；架构基本成形后以实测另定长期目标。详见 [TestCase v2 周转口径](../auto-test-case/profile-v2-native.md)。


> Status: active（实现=`experimental/ace/crates/native/src/{cache,link_driver,driver,
> incremental}.rs` + 783/787/788 受管 store 复用）。与
> [mir-native-scalar.md](mir-native-scalar.md)（语言面）配套。

## 函数单元与对象键

- 每函数一枚可重定位 COFF（保留 external symbol）；逻辑 symbol 由
  owner/声明/签名/私有 ABI 配置生成，不含绝对地址，不以 body hash 改掉
  callee 符号；entry wrapper/必要 runtime/链接输入 manifest 独立。
- key 轴=函数 MIR 语义内容/owner、读取类型/常量/callee 签名与外部符号计划、
  MIR 语义/codec 版本、Cranelift/backend 版本、target/CPU/flags/opt_level、
  私有 ABI/runtime/debug 策略；codegen 实际读到的 module 级信息完整入 key。
- callee body-only 改动恰重编该函数；caller 在未内联/只依赖签名时复用；
  callee签名变化使相关 caller 失效；函数重排不串引用。cache hit 证明
  `codegen_emit_units=0`（禁调反控），link/run 每次真实执行、不缓存 PASS。

## Linux 单元缓存 A09E（PLAN-1390）

[单元缓存](../../../crates/native/src/cache.rs) 的 `CoffMeta::for_unit_elf_target` 从显式目标绑定 triple、私有 ABI 和运行时标签。旧 `for_unit_elf` 始终对应 x86-64。ELF 仍使用 `mn-elf 1` 和 11 项键，保留长度、分页、内容摘要与逻辑符号复算。相同输入的 x86、ARM 和 Windows 不能共享对象。

[ELF 准入](../../../crates/av/src/elf_admission.rs) 以外部预期核机器号、导出函数、节表、字符串、符号范围和 RELA 的目标节、类型、符号索引及写入宽度。ARM 控制台单元还核指令对齐、零加数和 CALL26 指令位置。该结构检查不认证任意机器码语义。

- ARM64 的生产、写入和恢复均检查对象，拒绝时保留良品。旧 x86-64 写入允许污染测试构造坏副本，恢复时按同一结构规则和机器号 62 拒绝坏件。
- 元数据三轴不匹配报 `mn.admit.target`，配置与摘要不匹配按原字段报告，内部对象不匹配报 `mn.admit.elf`。重开后仍按键和实际载荷判定。

## store 生命周期（783 继承 + 818 新事实）

- **单元 COFF 缓存项不带 project**（783 put 带 project 自动 soft-root 会使
  体量 churn 永不可收敛）；manifest 按 787 R3-03 顺序发布摘旧 root；大对象
  按 ≤256KiB 页+manifest 落盘/恢复，publish 服从暂存上限。
- bad-address/owner/target/profile/callee-signature 与自洽异址/内层 manifest
  错配在实际消费门拒绝或 miss；同键异内容=受控 Conflict 且旧提交保留；
  hash 保留换对象=Conflict、活身份存活。无上游活缓存（仅 manifest+对象字节）
  仍可合法 link/run，不把 CheckedMir 从磁盘 trusted 标志恢复。
- 事务：stage→backup→commit 合同；link 失败/超时/发布 IO 失败保留旧产物
  byte-identical+回收 owned 暂存+准确恢复收据；发布目标被目录占据=用户财产，
  不备份不删除。

## D828 增量消费（history/回退）

- warm-up 一次全模块编译（828 前端+全单元层）→每 body 编辑=828 单 body 事务
  prepare→mn 门重验证该单元→恰该单元 COFF 重发（fp/代际仅它动）→commit→
  真实 link/run。未改单元 fp/代际不动、whole-module 阶段恒 0。
- **history 复用**：内容命中（改回历史 body）=cv→fp 映射从 A09' store 复用
  历史单元——零全模块工作、零重发、fp 回退、代际不跳；改回旧值即成正控。
- **批量编辑的接受事务边界**（PLAN-1032）：多单元变更集的文档/居民/history/
  代际是一次会话内事务——全部候选构建/验证/准入/产出成功后才切换；写 store
  的对象字节是内容寻址、无根可回收的副产物，失败批次可能残留已写页，但不
  等于部分接受：会话接受态（文档/居民/代际/history 键）不随之改变，A→B→A
  仍复用真实历史对象字节，失败不消耗 history 映射；尝试计数可单独增长。
- **语法回退**：828 语法增量 NoConvergence（合法编辑、引擎局限）=记录性
  **全请求回退**（`warm_edit_fallback` 标注，永不标记 incremental）：从
  **session 当前源**（含全部已提交编辑前缀，exactly-once 保留）重建，绝不
  从原始 request source 重建丢前缀；回退后整请求诊断按先诊断后结构准入
  传播（诊断拒绝按设计不达 link/run）。回退**不是增量样本**。

## 资源与周转硬门

- 受管数据 ≤48MiB 分区（MIR/符号 16、lowering/索引/codec 24、I/O 8，账本
  入 trace）、worker 私有峰值 ≤512MiB、含 link/PE 子进程请求树 ≤768MiB
  （5ms 采样器，瞬态 spike 反控）；单 COFF≤16MiB、对象合计≤64MiB、link
  输入≤128MiB、IPC 元数据 4MiB/stdout+stderr 各 1MiB。
- 水位 GC 真物理删除至低水位；lease 活则 manifest 存活、释放后全量回收；
  root 哨兵不动；≥32MiB 真不同 COFF 冷集+512 轮真实编辑/churn 门实测。
- **时间门**（§5.5）：warm session 单函数 body 编辑与合法签名重建的
  「请求准备→当前正确 PE 结果经父侧准入/比较」P90≤2000ms，含真实 link/run，
  不扣编译/IPC/排队——计时语义见
  [auto-test-case/architecture.md](../auto-test-case/architecture.md) 的
  rounds 协议（父侧观测连续窗口，含独立期望比较）。

## 源码拒绝与缓存语义（PLAN-911，SD-02）

- 真实源码拒绝（frontend/verify/commit 三类）**零缓存写入**：无 unit COFF put、无 manifest 发布、无
  history/cv_map 变化、resident 工作集与 unit 身份（fp/generation）恒等；拒绝不缓存 PASS，下一次独立
  操作（修复编辑或新进程 restore）按原身份真实执行。PLAN-932 实况：策略拒绝（含 typed
  `session-or-candidate` 的槽位/owner/env 安装身份族）同样零缓存写入，accepted prefix 的 session
  状态/目录/单元身份不被错误提交，拒绝后的下一合法 body 编辑与 fresh 等价（套件
  `native-warm-admission-932` fail→repair/历史 A→B→A 腿实证）；新进程会话恢复→首编辑仍归
  PLAN-929 的恢复统一接缝。
- 成功路径 hit/miss/publish/read-only 语义与 783/818/871 合同不变；`source-v1` 元数据（echo 字段、步骤
  记录内 refusal/body_work）不参与 unit 键或 manifest 指纹。
- 增量 warmup 顺序调整为 mn 单元编译先于 828 session（同编译器同源一次编译），对缓存键与产物无影响。

## Spark AACE 托管集合函数对象实验缓存域（PLAN-1486，SD-01）

- **域隔离与受控入口**：独立使用 `aace-spark-coll-fn-elf/1` 键域与 `aace-spark-coll-fn-ledger/1` 账本格式，不重释旧 `mn-elf 1` 或 COFF 键。仅在受信任父进程通过隔离实验入口（`--worker-experiment` 配置 `fn_cache`，或宿主显式 `--experimental-fn-cache <绝对路径>`）授权后启用；拒绝从用户程序、AQ01 线协议、环境变量默认值或符号链接目录加载对象。普通 `--worker` 与 `--no-cache` 强制零读取、零写入。
- **全量准入优先与键绑定**：每轮请求必须先完成整包解码、校验、`split_units` 与全部单元准入（含托管模式 `(true,false)` 与 `(true,true)` 双参数布局检查），再逐函数推导缓存键。键绑定 `owner`、`symbol`、`mode`、`target`、`abi`、`isa_identity_blake3`、`bridge_blake3`、`mir_rules_version`、`lang_err`、实际 `sched_callees`、布局描述符及剔除 `spans` 后的规范单元 MIR（已证 `collections_lower` 不读 `spans`/`lang_nonce`/`observe_lifecycle`）。包装器、`linux_support` 与全部运行时 shim 永不缓存，每轮按原路重建。
- **命中验证、隔离恢复与容量界**：命中须同时通过受管账本全字段匹配、当前单元 `imports` 匹配、长度 `≤16 MiB`、BLAKE3 摘要校验与 `ace_av::elf_admission::check_elf_unit(..., 183, Some(symbol))` 结构准入。任何损坏、篡改或错配均零消费，立即隔离至 `quarantine/` 并按原路冷发射与原子 `persist_noclobber` 重新发布；支持 `forbid_emit` 探针机械证明热命中零调用 Cranelift，且 `readback.isa_reads == emitted_units == misses`。超 `max_bytes` 预算时仅按最旧 `mtime` 淘汰非本轮活跃条目。
