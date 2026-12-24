---
plan_id: PLAN-1444
status: drafting
feature_name: "M5 · 生成前端六轴身份与持久解析缓存"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1444] M5 · 生成前端六轴身份与持久解析缓存

## 0. 变更摘要

用两套真实生成包把已有的前端身份判断接到持久缓存读写处。首批只缓存一个真实解析结果，证明错版拒用、失败保旧、冷建修复和下一进程命中。

## 1. 目标

同源同版可以跨进程读取并消费真实结果，命中时不再调用解析生产者。换包、换目标、改源码或缺少前端证据时绝不热用错版。记录实际拒因及结果字节，供 M5 SDK 后续接入。

## 2. 架构方案

沿用 `aac/store/store.at` 的 `frontend_identity_key`、`bound_build_identity`、`restore_bound_admit` 和 `publish_guarded_code`，结合 `aac/driver/query.at` 的 `frontend_fact_key` 与 `frontend_reuse_bound`。新建独立缓存命名空间，不迁移旧 AV 存储。Auto 判断准入，宿主只负责物理读写和调用生成版。

## 3. 技术栈

Auto 身份及查询模块、AV、受管存储、1438 真实装配和 Rust 跨进程测试。只缓存规范化 CST，实际解码后由消费者读取节点及其区间。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-incremental-driver.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../design/strategy/v06-m5-delivery-roadmap.md#spark)

[1437](../reports/plan-1437.md) 的 `crates/av/src/session.rs` 解决原持久会话缺前端记录时的严格恢复。[1438](../reports/plan-1438.md) 可从外部生成模块重开装配。`tests/incremental/tests/store.rs` 已核身份和准入码，三者尚不能单独证明某个生成版解析结果真的从持久库恢复。`crates/av/src/cache.rs` 提供存储开关和封装读写的实现参照。

**并行边界。** 独占新 Auto 模块、增量 store 测试增量和专用示例。使用已交的装配产物及现有存储，不等 1442，不改 1437 的兼容策略或 1430、1432 的入口。排除通用二进制缓存、SDK 安装和 IDE 会话。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。可与其余三案并行。键中区分编译器实现与生成前端六轴。只验本机真实命中和错误身份拒用，目标机装载另验。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 在新增 `aac/store/frontend_cache.at` 定义每条记录所需的来源。由已核装配取得 schema、profile、Overlay 顺序、方言映射、生成器及产物摘要，分开记录含实现身份的构建键、工具与目标、输入字节、查询种类及适用依赖。缺少必需身份时拒绝复用，避免拼接歧义。拒绝将标签或包内自报字段当作唯一预期。
2. 新增 `tests/aac-syntax/examples/m5-frontend-cache.rs` 用 `reopen_assembled_profile` 和真实执行结果驱动冷建。选择一份规范化 CST，固定解码规则和下游节点、区间读取。另起进程从受管存储恢复，先走 Auto 的键、依赖与内容校验，再解码使用。对照强制冷建和独立节点预期。命中验证禁用解析生产者，解码失败须转为明确拒绝。
3. 写回先准备再提交，失败、取消、过期和数据损坏分开记录。读到坏件后用实际原文重建，成功才发布新记录。用独立进程核失败前后的可见集、修复后真实热用及返回旧配置时的隔离。记录如何接入正式 SDK，不修改产品默认缓存。

交付时在上述路线回填提交、已验证的调用者、剩余接入和 M8.5 适用项，单独标明研发线与产品线的适用范围。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 身份与准入函数 → 生成版解析事实在实际写入和恢复处的约束 | 同源异配置不能跨包误复用 | AC-01、AC-02 |

## 6. 测试设计

以下为 Spark Linux ARM64 待执行项。work 与 review 运行定向验证和受影响完整组，merge 按冻结差异核最终并集。记录实际输入、命令、首败、重放、发现与执行数、排除原因及耗时。空集、平台阻断和未执行均不计通过。

`cargo test --offline -p ace-aac-incremental-conformance --test store`，`cargo build --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`，`cargo test --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`，`cargo t ace-aac ace-aac-incremental ace-aac-frontend`。示例验证从 `$P` 启动独立冷建和恢复进程，使用实际生产的包、同一受管库和隔离副本。按实际存储依赖补受影响组。

| ID | 输入与实际路径 | 独立预期和反控 |
|---|---|---|
| V-01 | 同一适用样本，用 auto 和 auto-plain 执行 A 冷建、A 重开、B 冷建、B 重开、回 A。另取以 `#[script]` 起始、main 返回 42 的样本，分别核 `file-mode-item` 有无 | 同版命中时生产者调用为零且树可解码、切片正确。首次 B 不能复用 A。回 A 与强制冷建一致。只比较键或计数不通过 |
| V-02 | 对合法记录独立改六个身份轴，每次只改一个并更新外层完整性。另测仅换实现身份及改输入、依赖、工具、目标、缺身份和无效装配 | 六次错配均拒热并能定位对应差异。无效包在装配处拒绝，不能算作缓存拒绝。保留构建键不变并去掉前端比较时反例必须变红 |
| V-03 | 截断有效载荷，改引用，注入取消、过期和提交失败，再正常冷建修复并新启进程 | 坏件不进消费者。失败不发布半件，不破坏其他有效版本。修复后下一次命中并读回实际节点与源码区间，旧 AV 兼容用例保持 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明真实冷热读、六轴失效和构建身份隔离，保留单轴反控与真实换包两类证据。
- AC-02 · work · V-03 证明损坏、失败、取消和修复在下一进程可辨，旧库语义不变。
- AC-03 · review · 独立复核 AC-01、AC-02 的真实调用、负控和兼容边界，核格式、告警、遗漏与 SD-01。
- AC-04 · merge · Spark 冻结复验通过，回填研发提交、规范和 M8.5 适用项，按仓规归档清理。

## 8. 执行步骤

确认后在 Spark 显式从含基线的 `aace-dev` 建 `plan-1444-dev` 专树 `~/.codex/worktrees/lang-1444/auto-lang`，记录实际起点和差额。跨仓用真实同级检出，禁用链接。登记 `P=~/autostack/plan-artifacts/plan-1444`，验证副本与输出仅放该目录。计划状态在 Spark `master` 维护。

- [ ] T-01 · work · 在新增 `tests/aac-syntax/examples/m5-frontend-cache.rs` 建两套实际解析、独立消费和强制冷建预期。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，新增 `aac/store/frontend_cache.at`，接实际读写，在 `tests/incremental/tests/store.rs` 通过 `run_files_str` 增加单轴反例。V-01、V-02，AC-01。
- [ ] T-03 · work · 接 T-02，在示例补故障注入与独立进程恢复，核解析调用次数、节点、区间及旧格式回归。V-01～V-03、§6 固定组，AC-01、AC-02。
- [ ] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [ ] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1444 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1444 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

## 10. 待澄清事项

若现有受管库无法在原键修复损坏，存储负责人须先验证隔离新代及可见性切换。涉及旧格式迁移、降低校验或更改全局淘汰策略时保留阻断另议。
