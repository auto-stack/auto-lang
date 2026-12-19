---
plan_id: PLAN-1403
status: executing
feature_name: M3.5 S4b · Linux 结构体按值调用
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-abi/linux-dynamic-scalar-provider.md, docs/specs/auto-abi/ffi-capability-gap-audit.md]
new_spec_components: [docs/specs/auto-abi/linux-aggregate.md]
touched_goals: []
affects: [auto-abi, auto-av, auto-native]
current_step: 0
total_steps: 7
---

# [PLAN-1403] M3.5 S4b · Linux 结构体按值调用

## 0. 变更摘要

承接用户分派的 S4b 完整交付，Spark 主办，限本仓，不推送。授权基线 57b21cb87，单独接收远端 fbaf3b975 的 Windows 1402 占号及计划，086056edd 原子取号。OS-100、UI-277、OS-103 独立，重构建错峰。

## 1. 目标

以相同原型的两种编译器、双向消费者及受检调用证明 AAPCS64 聚合按值行为。交付 SysV 分类、分发与交叉制备。消除 D-1398-01。保留 Win64 及原有拒绝边界。

## 2. 架构方案

在 foreign-contract 以目标和已验自然布局分类。AV 依进程选帧，按签名分配参数和回收返回值。核 Native 已开放目标的签名及发射，禁止 Linux 聚合套用 Win64。不能安全表达的静态路径显式拒绝，不扩展 1391 的运行时。

## 3. 技术栈

Rust debug/test、C、现有受检 AV/MIR 与 Cranelift，Spark AArch64 GNU，X1 Zig 交叉 x86_64 GNU。无 GUI 要求。

## 4. 需求分析与背景调查

依据 docs/specs/overview.md、docs/design/83-spark-native-linux-and-arm64.md §1.1 与 FFI、docs/design/strategy/{v06-m35-delivery-roadmap.md §2 S4b, ace-ffi-completion-roadmap.md FFI-4A.2}、docs/plans/archive/1398-m35-linux-ffi-scalar-provider.md §9、docs/plans/KNOWN-DEBT-AND-RISKS.md D-1398-01、docs/specs/auto-abi 下 checked-source-foreign-calls 和 SD-01/02。1391、1398 已在本地归档。当前 manual.rs 限 ARM 同步标量，foreign_exec.rs、native/src/{foreign_lower,lower}.rs 仍按 Win64 处理结构。av.rs 有 RecVal 与 CVal 桥，不能仅验证打包字节。

## 5. 详细设计

ResourceSig / CStructDef → manual 与动态准入 → AV 来源编译、MIR 校验、ForeignStubTable、同步帧 → C 或 Rust → CVal 解包。借用和结果缓冲活至调用结束，失败不发布。保留签名、能力、逻辑与物理 16 槽上限和更严条件，不引入变参、回调、异步、DLL 生命周期、源语言扩展或新目标。ARM 同类 1～4 个 f32/f64 含嵌套和数组先判 HFA，普通 ≤16B 按 GP，大对象副本和 x8。SysV 合并每八字节 INTEGER/SSE，两组不足整参上栈，MEMORY 参数按值、返回隐藏首指针。按实际 ISA 审查 Native。旧 Win64 profile 和摘要兼容。路线状态只更新 S4b、L-02 及债务。

### 规范增量

| delta_id | 操作 | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/linux-dynamic-scalar-provider.md | ARM 仅标量 → 增同步结构入口 | 准入 | AC-02 |
| SD-02 | modify | docs/specs/auto-abi/ffi-capability-gap-audit.md | L-02 单规则 → 分目标列交付和剩余 | 覆盖 | AC-02/03 |
| SD-03 | add | docs/specs/auto-abi/linux-aggregate.md | 新增分类、调用与拒绝、平台验证边界 | 复建 | AC-01～03 |

## 6. 测试设计

以下初始未跑。work 先 cargo test --locked -p ace-av-core --lib ffi_2a_repr_c_struct_and_enum_dynamic_dispatch_and_boundaries (V-01)，保持旧例。V-02 分类、整组溢出与回滚，跨两种 ABI 和 Win64，非法布局、超槽或不支持签名、错实参必须在调用前拒绝。V-03 新增显式制备器及集成测试，Small3 10/20/30 → 11/22/33、异质、浮点同类、超 16 字节、嵌套、标量相邻及返回的独立常量，C↔Rust 两方向，受检源及表调用。V-04 1398 原标量、Native 路径判据与 X1 --no-run，核 ELF、身份和交接。新增单例含清理 ≤10s，不在测试内编译。review 重核正反例，merge 冻结 cargo t ace-foreign-contract auto-bindgen，审计 ace-av/ace-abi/ace-native 混合组按 1398、1391 拆出 Spark 受影响可执行集成，列排除，不计作整组通过。

## 7. 验收标准

- AC-01 work，V-01 先红后绿，V-03 跨编译器值一致。
- AC-02 work，V-02/03 对目标、参数和返回分类生效，反控有效，无 Win64 改约。
- AC-03 work，V-04 同版标量和受影响消费者无回归，W2、OS-102 各列未验和复建。
- AC-04 review，核冻结差异、健康、遗漏、SD 和用例成本。
- AC-05 merge，冻结门、快进、归档、守卫清理、批量到期核对。

## 8. 执行步骤

主检出唯一计划，实施树 /home/zpm/.codex/worktrees/lang-1403/auto-lang，plan-1403-dev，同组 detached auto-down。暂存 /home/zpm/autostack/plan-artifacts/plan-1403/auto-lang。

- [ ] T-01 work · 基线及 V-01，核 crates/av-core/src/foreign_exec.rs，AC-01。
- [ ] T-02 work · 接 T-01，crates/foreign-contract/src 新分类、manual.rs 及 Native 两入口，V-02，AC-02。
- [ ] T-03 work · 接 T-02，foreign_exec.rs 和 Linux 帧，V-01/02，AC-01/02。
- [ ] T-04 work · 接 T-03，crates/av/{examples,tests} 新夹具及 V-03，AC-01/02。
- [ ] T-05 work · 接 T-04，V-04、SD-01～03 和交接，AC-03。
- [ ] T-06 review · 接 T-05，docs/reviews/plan-1403.md 独立复审，AC-04。
- [ ] T-07 merge · 接 T-06，终门及 docs/reports/plan-1403.md、归档与清理，AC-05。

## 9. 复审记录

stage: new · PLAN-1403 r1 · outcome: pass · next: work。S4b 既定分派含实施、验证、收尾，呈现 r1 后按该授权执行。无新范围授权。

## 10. 待澄清事项

暂无新增决策。若需扩展调用合同或放开其他能力，先交维护者确认。W2 与 OS-102 的实跑由对应负责人签收。
