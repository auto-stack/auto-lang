# Design 85 · AACE 原生优化的分层与自举验证

2027-01-01 · **已定方向**　1483、1490 已按确认的 r1 交付，其后直接优化 AACE，不为手写 RACE 单独实现优化。[专项独立于 M9～M13](strategy/v06-ace-performance-roadmap.md#parallel)，分为**冷编译算法/代码生成降本**与**回归 [Design 40](40-compiler-artifacts-and-cache-lifecycle.md) 四级原子增量缓存（恢复 `P90 ≤ 2000ms` 编辑周转）**两条协同主线。实施边界、指标和顺序见[专项路线 §2](strategy/v06-ace-performance-roadmap.md#order)。本文不改变产品默认、公开模式、认证或 M8.5 的任何签收条件。

## 1. 优化谁，量什么

桌面应用的受检语义、静态装配和 AA2R 对齐见 [Design 78 §5.1](78-v06-aace-and-product-architecture.md#desktop-parity)。下表计量原生工具链，桌面首绘、事件、宿主与持久化开销按[真实应用路线](strategy/v06-m9-m13-delivery-roadmap.md#desktop-parity)单列。

[M7 自举](../guides/m7-bootstrap-signoff-checklist.md)和 [M8 净仓候选](../guides/m8-candidate-signoff-checklist.md)已经在 Spark 签收，且与性能线独立。两次签收均未验证本批候选。以 [Design 78 的分工](78-v06-aace-and-product-architecture.md#ace-impl)为准，后续由 Auto 持有语言级决策，保留能脱离 RACE 源码前端运行的 Rust 机器后端。只在 Spark Linux ARM64 立项。[M8.5](strategy/v06-m85-delivery-roadmap.md) 已签收双轨并行，保留 RACE 默认及手写语法。默认替换与退役按 [Design 78](78-v06-aace-and-product-architecture.md#desktop-parity) 后置到 M9+ 或 v0.6 收官。

| 要回答的问题 | 真实生产者和终点 | 可以认领的结果 |
|---|---|---|
| 既有试验如何影响第一代编译器 | [Rust 直接 AC](../../tests/aac-gen1/src/direct_ac.rs) 编译 Auto 源到 debug Gen1，再执行冻结样本 | 1483 的配置对照、1490 的热点与反例。保留原始分母和判据，结论只在原版本成立 |
| 用户能多快拿到正确结果 | [显式 AACE CLI](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 的 build → SDK 中的 AAC → ABC → Bridge → LLD → 实际运行 | 从工程变更到独立断言的耗时、整批成本、峰值和命中。另列可执行文件的运行性能 |
| 优化能否传给下一代 | [gen-next](../../tests/aac-gen1/src/bin/gen-next.rs) 调用已核父代 AAC，编译同一份编译器与 Boot 源码，Bridge 实际发射并链接 | 逐代编译和运行、编译器自身命中、同配置固定点、离线恢复与真实工程重建 |

Rust 调度器、ABC 消费重验、Cranelift 和 LLD 均可保留。应用和自举计时段要求无 RACE 前端、无旧 project.rs、无隐式替换。若工具制备仍需遗留依赖，单列依赖与成本，未通过净仓复建前不得宣称可脱离。RACE 只承担既有对照、历史种子与恢复职责。

<a id="mir"></a>

## 2. Auto 中端只做有真实命中的语言级决策

[现有普通入口](../../aac/hir/core_hir.at)先由 lower_base 产生函数、槽、块、指令和操作数，verify_base_with_blame 通过后由 encode_base_abc_with_foreign 发布。**建议**在二者之间由 Auto 对一个基本块的一条局部规则试验，原程序先受检，候选重新验证，Bridge 再核 ABC 和布局。保持来源、值、首错、陷阱、移动、借用、清理、跟踪和预算。缺事实就保留原指令；一旦候选验证失败，整次实验失败并保留旧良品。详见[中端设计](strategy/ace-middle-end-optimization.md)。

- 仅显式实验的原生 build 与自举编译可选择规则。run 也向 AAC 请求 MIR，不能用 `AAC1047_HIR=mir` 作为原生标志。check、AAV、CT、AA2R、诊断 mir-raw、普通 ABC 和认证入口均保留现行路径。
- 从 1490 带回候选、淘汰原因与反例，在当前 AAC 上重新定位。旧提议须同时满足原案允许的范围与新负载的合法性。没有候选就记录不实施。新发现超出原范围的规则另提案。
- 先对照同一编译器关闭与开启时的受检表示、命中位置和最终产物。插桩只用于归因。测量时分开记录运行编译器和运行用户产物的收益。

[首个中端编译成本实验](strategy/ace-middle-end-optimization.md#ordinal)针对 AAC 处理文本常量时的重复扫描。相同输入要求 ABC 完全一致。程序改写仍遵守本节的原始与候选双重验证。

<a id="bridge"></a>

## 3. 优化 AACE 调用的后端

[Bridge](../../crates/aac-bridge/src/execution.rs) 先做消费准入，再按实际 profile 分流。M8 CLI 的集合与闭包和 Spark 自举的集合走 hosted。[该发射器](../../crates/native/src/collections_lower.rs) 已用 speed，普通集合用 none，寄存器分配沿用后端默认值。标量、外部调用、包装与 shim 各有入口。1483 的 none 对照不能充当所有入口的现状。

拟由可信宿主通过隔离实验入口传递不可变配置，绑定 SDK、实际工具和请求，逐单元读回 ISA；不改公开 AQ01/AR01 格式。先做配置差分，再按实测成本依次检查上下文复用、函数对象复用、单线程驻留、受限并行。无收益可以逐项否决。不得把 RACE 的 closures_driver 二次降级假定为 AAC 的成本。详见[后端设计](strategy/ace-cranelift-optimization.md)。

- 将语义规则、参数、版本和消费者用途绑定到 ABC 的来源记录和上游查询键，保持 ABC 字节格式。对象及下游查询键另含发射配置和工具身份。追踪 SDK、前端、目标、ABI、能力、预算、运行库、nonce 等实际依赖。分别核验 gen-next 的 stage1、stage2 与函数缓存。证明某层复用时，上层不能跳过被测路径。
- 冷建、切换、重开、签名和函数体变更、撤销、坏件恢复均查最终消费者。缓存不能授予权限、掩盖旧错或放宽重验。拒绝错件，失败不发布半成品，复核下次读回。比较无缓存语义及独立预期。
- 固定累计资源上限和截止。AR01 仍要交付完整响应，计入父子重复驻留。未证明单线程上界前不启动并行。先核会减少多少真实工作，再承担实现复杂度。

<a id="generations"></a>

## 4. 自举与产品的独立复验

1. 固定上一版已验 AAC、源码闭包、前端、工具、平台和授权。若需跨版，隔离使用历史工具编译新源，分别记录旧编译器与新源的身份，保留每个过渡代，不修改正式准入。首个含本次实现的实验编译器记为试验 Gen1，保留实际代号映射。旧种子不支持新源时先定位兼容缺口。各案命令中的普通 gen-next 仅作原路对照。实验臂由驱动另加 1520 拟设的 `--experiment-parent "$RECEIPT"`，独立标记后代，禁止只靠 --no-cache 区分实验身份。
2. 在同一配置内用试验 Gen1 产生 Gen2，再以 Gen2 产生 Gen3。记录真实父子摘要、生成式前端、规则实际命中、ABC、对象和 ELF。禁用种子及分层缓存做一次独立冷重建，比较 Gen2 与 Gen3。跨配置核行为及诊断，允许合法代码生成差异。
3. 重放 M7/M8 的逐代语料、负控、三路恢复与净仓 SDK。检查 AA2R 无 Auto 种子恢复是否真实重建新增 Auto 模块。历史 RACE 仅作第三路恢复输入。以新版本重做对照，不改历史标签、验收结果或默认值。
4. 分别建议采用、限定实验或否决。未覆盖平台、未重建产物和未交付能力逐项列出。若影响 M8.5 已冻结的源码、配置、工具或 SDK，提交差异与重验范围给对应站点；未重验前不得替换冻结件。选择默认、公开新选项或放宽合同另行裁定。

<a id="four-level-cache"></a>

## 5. 回归 Design 40 四级原子增量缓存与 1～2 秒开发周转（2027-01-01 补充）

**现状诊断（已交付 vs 待接线）。** 既有 RACE / Rust ACE 体系（`D828 + PLAN-818/858/1390`）已实证基于 `ManagedStore` 的四级缓存与 `P90 ≤ 2000ms` 编辑周转硬门。迁移至纯 Auto AACE（M4～M8）时，策略与协议原语已迁入 Auto（`aac/store/{store,frontend_cache}.at`、`aac/driver/{query,project_session}.at`、`aac/syntax/syntax_incremental.at`），但生产编译主路径（`m8-aace-cli` → `source_catalog.at` → `core_hir.at` → `aac-bridge`）先以整工程批处理落地以闭环自举，四条缓存接缝尚未贯通；同时 PLAN-1562 后的 100 Hz 画像揭示 `collections_lower.rs` 对每函数每标量无条件发射 `mn_coll_frame_leave`（24.5%）/`mn_coll_share`（15.2%）/`mn_coll_frame_open`（13.1%）合计占 52.9% 自耗时，直接抬高冷建与单次未命中成本。

**四级缓存架构闭环（2027-01-02 已全部达标合入并归档，见[专项路线 §2](strategy/v06-ace-performance-roadmap.md#order)）：**
1. **冷编与单次未命中降本（[PLAN-1583](../plans/archive/1583-aace-collections-codegen-fastpath.md)，已达标归档，`master@4803f0c72e`）**：在 `collections_lower.rs` 完成无所有权标量内联读写与槽位分区、只读容器参数借用及零托管槽免帧，保持跨函数细胞 ABI 与所有权/错误语义 100% 等价；Spark 42/42 绑核实测 79 模块 `B_AB -42.66%`（`666.62 → 382.24 s`）、`M_AB -42.27%`（`41.71 → 24.08 s`）、三桩样本 `-84.30%`。
2. **L1 文件级持久解析缓存（[PLAN-1584](../plans/archive/1584-aace-incremental-parse-cache.md)，已达标归档 + `SD-01`）**：将 `m8-aace-cli` 接入物理隔离持久化库 `store/l1-parse/`，在 `parse_page_cache.at`/`frontend_cache.at`/`semantic_driver.at` 落地 `AC1584P1` 紧凑 delta+varint 相对 AST 页；81 模块 `s-project` 单文件编辑解析中位 `1,582 ms`（`68.68×`）、4 路并行冷析 `35.40 s`（`3.07×`），全量 `s.abc` 逐字节一致。
3. **L2 模块导出接口 + 函数体原子查询/分片 ABC（[PLAN-1585](../plans/archive/1585-aace-module-interface-and-query-cache.md)，已达标归档 + `SD-01`）**：守住 `s.abc = 8,362,203 B < 8 MiB` 硬限，以最小 Auto 符号表导出（`+37` 行）+ 纯 AACE 宿主 `l2_cache.rs`/`abc_link.rs` 贯通 Pass 1 `A-06` 摘要、Pass 2 `query.at` 逐字节对齐正负依赖查询与 AVAD 分片链接（含 `verify_abc`/`verify_mir`）；81 模块单函数体编辑 `paged_file.at` 中位 `950.7 ms`、`core_hir.at` `572.0 ms`（`≤ 1,000 ms`），冷建开销 `-3.70%`。
4. **L3 函数级 `.o` 缓存 + 常驻会话贯通（[PLAN-1486](../plans/archive/1486-ace-gen1-function-cache.md) → [PLAN-1586](../plans/archive/1586-aace-resident-session-2s-turnaround.md)，已达标归档 + `SD-01`）**：1486 在 `aac-bridge` 落地隔离域 `aace-spark-coll-fn-elf/1` 函数级 `.o` 缓存（4,137 单元 Bridge `-85.57%`）；1586 通过 `m8-aace-cli session` + `ace-aac-bridge --worker-session` + `resident_session.rs` 贯通 L1→L2→L3→L4 单事务流与租约保护水位 GC，在 Spark `cpu15-18` 正式恢复 **`P90 ≤ 2000ms`** 硬门（4 模块日常工程 `P90 = 46.99 ms`，81 模块 4,177 单元自举工程 `s-project` `P90 = 1,469.70 ms ≤ 2000 ms`，0 剔除）。
