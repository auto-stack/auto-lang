---
plan_id: PLAN-1402
status: drafting
feature_name: AV 预制 C 库的生命周期与缺件诊断
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av]
current_step: 0
total_steps: 5
---

# [PLAN-1402] AV 预制 C 库的生命周期与缺件诊断

## 0. 变更摘要

用户指定先在 Windows 修复并复验 [1400 §9](1400-m35-windows-native-abi-acceptance.md) 的 [D-1400-01、02](KNOWN-DEBT-AND-RISKS.md)，再推进 M3。授权基面 bb518bb28b。范围限定 auto-lang 的加载器、同入口回归及验收记录。

## 1. 目标

C 函数在合法调用期间始终可用。最后持有者退出后释放成功装载，失败途中也只释放一次。缺失 C DLL 与摘要不符有不同的准备诊断。

## 2. 架构方案

沿用 ForeignStubTable 的代码映像引用与 Drop 顺序，C、Rust 共用现有所有权机制。AV 装载与免装载的 Native 检查复用读取逻辑。不引入新生命周期或修改 ABI。

## 3. 技术栈

Windows x64 MSVC，Rust、Cargo 固定组、nextest、PowerShell 7、同版 prepare-av-providers 和 AV worker。

## 4. 需求分析与背景调查

见[总览](../specs/overview.md)、[AV 现行合同](../specs/auto-av/language-parity.md)、[W2](../design/strategy/v06-m35-delivery-roadmap.md#w2)。基面 crates/av/src/foreign_source.rs 的 load_prepared_c 成功分支缺少 Rust 已有的 pin_code_image，失败分支手工释放。AV 和 load_provider_for_native 对读取不到 C 动态库均报 foreign.artifact。1400 在旧树实测文件占用 32 和失败分类偏差，主线相关代码相同。1398 仍负责后续跨平台交付。

## 5. 详细设计

装载成功后在注册符号前即让空表持有库，出错统一退栈。按实际文件读取错误分类，保留先验身份、摘要和符号检查，禁止回退搜索。Native 只验产物，不在当前进程加载。改动与测试限 `D:/autostack/.wt/lang-1402/auto-lang`、plan-1402-dev，auto-down 同组，材料登记于 `D:/autostack/plan-artifacts/plan-1402/auto-lang`。

### 规范增量

SD 为空。恢复既有合同，不改变格式、能力、目标或调用方式。关闭后更新债务、1400/1401 和路线状态。

## 6. 测试设计

- V-01 在独立副本上经 load_provider 持有两张表，撤一张仍可调，最后释放后库可写。重放 1400 同路径 1→11、Rust 3→13、七参以及第二个导出丢失，核真实映射、失败回收和重装。
- V-02 仅缺库时，直接加载、普通 worker 与 Native 均拒为 foreign.prepared。坏摘要仍为 foreign.artifact，恢复后可调用，核同名 PATH 不能代替原件。新增用例只消费预制产物，单项 ≤10s。
- V-03 Windows 专树先查机器和组，`cargo t ace-av --prepare-only` 后用同份清单 `--run-prepared`，补受影响原生入口与同版集成。保留首次红、实际覆盖与耗时。Linux、WSL 与正式压力不在此机运行。

## 7. 验收标准

- AC-01 · work · V-01 合法调用、部分失败、最后释放与原地换版成立。
- AC-02 · work · V-02 区分缺失与错件，错误无调用，恢复可用。
- AC-03 · review · 独立核 AC-01、02、引用顺序、拒绝路径、遗漏与健康检查，核规范影响。
- AC-04 · merge · V-03 冻结合并门通过，归档与守卫清理完成，W2 接收。

## 8. 执行步骤

- [ ] T-01 · work · 核授权基面、两个原反例、同组依赖与真实入口，V-01、02，AC-01、02。
- [ ] T-02 · work · 接 T-01，修复 foreign_source.rs，补 c_provider_1125 回归，V-01、02，AC-01、02。
- [ ] T-03 · work · 接 T-02，实测新增用例与原探针，V-01、02，AC-01、02。
- [ ] T-04 · review · 接 T-03，独立复审冻结修复和验证范围，AC-03。
- [ ] T-05 · merge · 接 T-04，完成 V-03 和合入归档，关账交还 W2，AC-04。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1402 r1 · outcome: pass · next: work。执行范围即本轮用户明确指定的两个既有缺陷及复验。

## 10. 待澄清事项

无。仅验证 Windows，其他平台按原负责人安排。
