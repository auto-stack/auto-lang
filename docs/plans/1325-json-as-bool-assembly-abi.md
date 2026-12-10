---
plan_id: PLAN-1325
status: drafting
feature_name: JSON 布尔转换的 Rust ABI 与装配校验
author: [codex]
created_at: 2026-12-10
updated_at: 2026-12-10
plan_revision: 1
supersedes_spec_components:
  - docs/specs/stdlib/design/backend-assembly.md
new_spec_components: []
touched_goals: []
affects: [stdlib-assembly, json, a2r, web-generation]
current_step: 0
total_steps: 5
---

# PLAN-1325 · JSON 布尔转换的 Rust ABI 与装配校验

## 0. 变更摘要

为 Auto 源码的 JsonValue.as_bool 接通可证明的 Rust 返回值适配。OS-062 T-04 的 Notes 和纯 API 最小项目都在严格装配阶段遇到公共 int 与 Rust bool 的漂移。

## 1. 目标

维持现行 Auto 公开签名与数值 0/1 语义，保留 Rust 公共宿主函数的 bool 签名。真实生成器在调用边界输出与 ABI 相符的值，并提交可由严格装配独立核对的发射证明。

## 2. 架构方案

Auto API 源 → ACE Web Rust 发射器 → JSON 宿主调用加 bool→int 适配 → 标准库装配核对公共声明、发射和 producer → Rust 调用方。以现有 JsonValue.has_key 的 BoolToIntIf 契约为先例。

## 3. 技术栈

当前 auto-lang master、ACE Web Rust 发射器、auto-stdlib-assembly、Rust dev/test。Windows x86_64 MSVC 与 Linux x86_64 GNU 分别验证，Linux 的 WSL 结果归开发验证。

## 4. 需求分析与背景调查

- OS-062 在 SDK 1179d4aac2 上记录真实失败、纯 API 最小复现和 Windows 常量布尔对照。用户授权先在语言仓独立立项修复，再续 OS-062。 [OS-062](https://github.com/auto-stack/auto-os/blob/main/docs/plans/062-linux-native-rqhost-admission.md)
- master d6aa2f1bdf 已经过 PLAN-1320，旧发射器已经移除。当前生产证明入口是 crates/auto-generation-core/src/shared_generation.rs 消费 ACE Web 发射文本。OS-062 保留 PLAN-1319 组合的证据，恢复时须显式选择兼容组合并重验源和运行时。
- stdlib/auto/json.at 与 json.rs.at 约定返回 int 0/1。auto-host-runtime 与 a2r-std 现有 Rust producer 保留各自签名。 [装配规范](../specs/stdlib/design/backend-assembly.md)

## 5. 详细设计

沿用现有严格契约机制，只为经实形核对的 as_bool 调用接入适配。校验继续拒绝直接返回 bool 的未适配发射，以及错误参数、错误返回和错误包装。覆盖 JsonValue 正常接收者和实际受支持的调用拼写；任何字符串视图变体须以独立 producer 实形与既有调用证据为准。显式需要 bool 的下游以公开返回值构造谓词。保持其他 JSON 符号的现有行为。

### 规范增量

SD-01 · docs/specs/stdlib/design/backend-assembly.md · 从登记 as_bool 未适配漂移到记录仅接受验证过的 0/1 适配。公共类型及拒绝漂移原则不变。AC-01、AC-02。

## 6. 测试设计

| ID | 入口 | 观察 |
|---|---|---|
| V-01 | Web API 真实 handler 与 companion 发射、装配 | JSON true、false、非布尔分别返回 1、0、0；发射 proof 与 producer 对齐；覆盖当前有效调用拼写 |
| V-02 | 独立严格装配 | 直接 bool 和伪装适配仍拒绝；相邻已支持的 has_key 保持，已知未修漂移继续具名拒绝 |
| V-03 | Windows 和 Linux 各用同一最小 Auto API 源生成并编译 Rust，再执行生成代码 | 核对 0/1 值及真实平台产物；区分程序集、编译与执行，附工具和源版本 |

## 7. 验收标准

- AC-01 · work · V-01、V-02。明确 0/1 适配通过，公共及宿主签名保持，非法发射严格拒绝。
- AC-02 · work · V-03。Windows、Linux 最小复现重放并消费实际产物。
- AC-03 · review · 独立核验修复提交、三项验证和规范增量。
- AC-04 · merge · 落地并回填 OS-062 依赖，独立 Plan 归档。

## 8. 执行步骤

- [ ] T-01 · work · 追踪现行发射路由和严格 proof，实现 ABI 保持的适配并验证真实发射与负控。AC-01。
- [ ] T-02 · work · 运行受影响固定组及双平台最小复现，绑定版本和产物。AC-01、AC-02。
- [ ] T-03 · work · 冻结提交与证据，准备 SD-01 和 OS-062 兼容组合交接。AC-01、AC-02。
- [ ] T-04 · review · 独立复核，绑定提交及 Plan revision。依赖 T-03，AC-03。
- [ ] T-05 · merge · 落地、规范沉淀、归档及回填 OS-062。依赖 T-04，AC-04。

## 9. 复审记录

- 2026-12-10 · stage: new · PLAN-1325 r1 · outcome: pass · next: work。用户已授权 ABI 保持的修复和双平台最小复现，OS-062 产品验收仍归该计划。

## 10. 待澄清事项

OS-062 原锁定的 legacy 组合与 PLAN-1320 后组合的消费路径须在接回时核实。产品端 Windows 模式及干净 NixOS 安装前置保持原合同。
