---
plan_id: PLAN-1463
status: drafting
feature_name: "M5 · Spark Auto 编译时执行入口与桥接域核验"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1406, PLAN-1441, PLAN-1449, PLAN-1454]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 7
---

# [PLAN-1463] M5 · Spark Auto 编译时执行入口与桥接域核验

## 0. 变更摘要

**P0 · drafting 0/7 · 现在可做 T-01～03。** 用 Spark 原生 ELF 从 Auto `invoke_ct` 进入真实桥，核对请求域与返回值。1455 前仅加隔离探针，允许如实记录首败。生效后复现并按证据决定是否做最小修复。失败未解决不得签过。

## 1. 目标

把 1441 留下的 CT 调用关系验证到实际进程、帧和类型值。区分入口未到达、传输失败、域拒绝、MIR 身份错误和合法执行。交 1460 可复查的调用依据与 M6 保留的 Rust 服务清单。

## 2. 架构方案

同一合法 ABC、输入身份与时间预算分两路。参照路显式提交 `Domains::spark(Mode::CompileTime)`，被测路让原 Auto 入口自己构造元数据。两路分别启动真正的 `ace-aac-bridge --exchange`。独立校验响应与已知标量值，禁止在驱动中替换生产请求或把 Rust 直调当成入口通过。

## 3. 技术栈

仅在 Spark Linux ARM64 工作。合流前从 1454 签收的 C4（`a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`）显式建 `plan-1463-dev`，专树 `~/.codex/worktrees/lang-1463/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1463`，真实同级检出，禁止链接。单独使用 target、工件与可写缓存。主检出只记账、接收与跑规定批次。重构建与 1455 错峰。RACE 保持产品默认，AACE 显式启用。Windows、Aunix 验收及替换归 M8.5。

## 4. 需求分析与背景调查

[规范入口](../specs/overview.md) · [服务边界](../specs/auto-ac/aac-service-boundary.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m5-third) · [M5 第三批](../design/strategy/v06-m5-delivery-roadmap.md#third) · [1454 C4](../reports/plan-1454.md) · [1455 生效条件](../design/strategy/v06-m4-delivery-roadmap.md#mainline)

- C4 `aac/host/cte-entry/invoke.at` 的 `invoke_ct` 在 build、host、target 三处写入 `x86_64-pc-windows-msvc`。`crates/aac-bridge/src/{protocol,execution}.rs` 在 Spark 核本机 AArch64 三域及 `av-value/1`、`hosted-av`。静态差异尚未证明真实故障。
- `crates/aac-bridge/tests/spark_hosted.rs` 两例在 Rust 侧制备请求，Auto 调 `app.client.exchange`。保留原例。`support::fixture(false)` 的身份不能直接代替入口指定的 `app.main` 和 `auto.mir.av-data/1`。先对齐这些字段再测域。
- `tests/aac-gen1/src/lib.rs` 嵌入 `invoke.at`。若有改动必须核 [1449](../reports/plan-1449.md) 两种 Gen1 和缓存失效。1457～1459 持有装配、会话和 SDK。1464 仅验语义模块。与 [1460](1460-m5-aace-implementation-selection.md) 只交换实际路径、证据和未判原因，互不代签。

## 5. 详细设计

1. 新增 `crates/aac-bridge/tests/m5_spark_ct_entry.rs` 和同名子目录下的独立 Auto 驱动。复用公开装配能力，`sys_product_backend → build_stdlib_ac_linux_for_target → run_aarch64_elf`。真实 `invoke_ct → exchange → spawn5`，核 ELF 架构、工具身份、请求及响应关联。不得改共用支持、生产源码、门禁、锁或配置来获得首测绿灯。
2. 用 `MirModule::new_data`、`OwnerScope` 和 `MIR_DATA_SCHEMA` 建无能力、无全局初始化的合法标量模块。预先解码、校验并独立执行，固定期望。保存实际帧或可复验的摘要、类型、失败码和文件清理结果。若需观测帧，用测试侧透明转交，另跑原工具直连，不能改写内容。
3. 按单变量分别破坏域、ABI、身份、期限和请求关联。参照路不绿先定位夹具。仅在其它字段一致且实际返回 `bridge.domains` 时归因于域。若未进入桥，保留阻塞点和最小重现。
4. **合流门。** 提前只做 T-01～03，记录 C4、工作提交 W、路径、首败和未验项，留树并保持 `executing`。不把实现、工件或结论带入 1455 的任一父或候选。若 1455 在此期间生效，按实际进度交接。须等两父合流点 M 快进、落地复核且登记生效。确认 M 未撤销且为最新已验主线 H 的祖先，核 `C4..W`、`C4..H`，在原树合入 H 得 N，独立核 `H..N` 仅本案变更。在合流后才开工的直接从 H 建树，在 T-04 核 C4 差额与实际工作提交。工具、依赖及受影响结果在新树重验。回退或结论未定时保留原证据，暂停迁移、采用与合入，不双写。
5. T-05 仅在迁移后仍证实域缺陷时，修改 `invoke.at` 的本机域构造及必要的直接装配点。由可信宿主配置区分平台并复用已有域定义，保留 Windows 原合同。不得将三域全局改为 Linux、放宽桥校验、允许任意调用者注入或失败重试换轨。其它根因单列交归属方，待闭合复验。未复现则保留回归及原因，无依据不改生产实现。

### 规范增量

SD-01 · [aac-service-boundary.md](../specs/auto-ac/aac-service-boundary.md) · AC-02～05。现有说明覆盖桥侧准入。若修复生效，补 Auto 入口选择本机 CT 域的可信来源、拒绝条件与真实验证范围。若仅固化测试且既有合同不变，复审注明无增量并清空对应元数据。M6 另行负责服务替代。

## 6. 测试设计

均待执行。按 1406 在本树制备集合库和 GNU 链接器，显式设置 `AUTO_PLAN_ARTIFACTS`、`ACE_LINUX_ELF_LINKER`、`ACE_AAC_COLLECTIONS_LIB`。核路径、版本和摘要。固定组未包含独立 Spark ELF 测试，两种入口都跑。

```bash
cargo test --offline --locked -p ace-aac-bridge --test spark_hosted --test m5_spark_ct_entry -- --test-threads=1
cargo t ace-aac-bridge
```

| 用例 | 独立判据与结果 | 验收 |
|---|---|---|
| V-01 | 原两例、合法 ABC 离线执行和正确三域的参照路均返回已知值。故意清空 owner 或错配 schema 触发身份拒绝，区分 `bridge.mir-identity` 与域错误 | AC-01 |
| V-02 | 未改入口的 ELF 真调用。核 `CtResult`、关联摘要、值类型和值。桥拒绝时分辨 `status=1` 的失败帧与传输错误。提前首败保留，最终须正确返回且无残留 | AC-02 |
| V-03 | 分别改一域、ABI、响应关联及返回类型，必须拒绝。过期和大于 10000 ms、含非法字符的 64 字符 pin、非法预期值在相应层失败。预置文件冲突不覆盖也不误删，正常和失败均核自建文件清理。按原例核 `MN-COLL` 存活、无效及元数据计数归零，分配非零且与释放数相等 | AC-03 |
| V-04 | 迁移后用新工具重放 V-01～03。若改入口或其嵌入点，独立重建 `debug`、`release` Gen1，核旧缓存拒用，按 1449 制备 `AAC1053_GEN1_DIR`，补 `cargo t ace-aac-gen1 ace-aac-bridge` 和受影响的 C4 实际用例。实际编译后端与 ACE 实现分别登记 | AC-04 |

## 7. 验收标准

- AC-01 · work · 参照和输入独立成立，未偷换身份或跳过原例。
- AC-02 · work · 真实入口可复建并返回已知类型值。仅凭静态检查、进程成功或直调结果不得通过。
- AC-03 · work · 错域与错身份可区分，超时、关联与文件负控有效，无放宽默认。
- AC-04 · work · 在已生效主线上重验，登记改或不改的依据及嵌入消费者结果。
- AC-05 · review · 独立重放两路、最小首败及拒绝，核差额、SD-01 和未验项。
- AC-06 · merge · 受审结果仅回主线，交 1460 和 M6 调用证据、限制与回退依据。

## 8. 执行步骤

跟踪器与 §9 逐任务记录基面、提交、命令、输入、首败与复验、执行与排除数、准备与运行用时、未验范围。复审查遗漏、延后、绕行、格式与告警。按最终受审提交核固定组与消费者并集，按 `covered_commit` 核到期批次，`cargo t all` 仅在规定窗口于主检出单实例运行。

- [ ] T-01 · work · 冻结输入，建立原例与参照值。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，新增独立真实入口探针，记录实际结果。V-02，AC-02 初测。
- [ ] T-03 · work · 接 T-02，完成单变量反例，保留 W 和待复验清单。V-03，AC-03 初测。
- [ ] T-04 · work · 接 T-03 和 1455 生效，按 §5 迁移并复现。V-01～03，AC-01～03。
- [ ] T-05 · work · 接 T-04，按归因做最小修复或保留纯回归，完成全套复验。V-01～04，AC-01～04。
- [ ] T-06 · review · 接 T-05，独立复审，新增 `docs/reviews/plan-1463.md`。AC-05。
- [ ] T-07 · merge · 接 T-06 通过，核主线差额和冻结验证，仅合回 `master`。按审定结果沉淀规范，新增 `docs/reports/plan-1463.md`，回填路线，归档并按守卫清理。AC-06。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1463 r1 · outcome: pass · next: work / T-01。用户批准 M5 第三批四案。依据 `master@73837dd000` 上的 Design 78、M5 §2～3、1454 r3 报告与 C4 源码，Spark 取号 `68335d28d1`。仅立案，未执行实施与验收测试。

## 10. 待澄清事项

无立案阻塞。T-03 由桥接维护方判定首败层次。涉及公共域协议或超出本案范围的生产改动时，先提交独立变更建议，不以跳过、替身或扩大权限结案。
