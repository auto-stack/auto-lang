---
plan_id: PLAN-1325
status: archived
feature_name: JSON 布尔转换的 Rust ABI 与装配校验
author: [codex]
created_at: 2026-12-10
updated_at: 2026-12-12
plan_revision: 1
supersedes_spec_components:
  - docs/specs/stdlib/design/backend-assembly.md
new_spec_components: []
touched_goals: []
affects: [stdlib-assembly, json, a2r, web-generation]
current_step: 5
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

沿用现有严格契约机制，只为经实形核对的 as_bool 调用接入适配。校验继续拒绝直接返回 bool 的未适配发射，以及错误参数、错误返回和错误包装。覆盖 JsonValue 接收者与模块限定调用。发射器先构造并记录公开的 0/1 投影，在显式 bool 上下文中用该投影与 0 比较，保留已有谓词调用。其他 JSON 符号及字符串视图变体沿原支持边界。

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

实施树 `C:/Users/zhaop/.codex/worktrees/lang-1325/auto-lang`，分支 `codex/plan-1325-dev`，基线 `46defd9cb6`。双平台材料归 `D:/autostack/plan-artifacts/plan-1325/`。

- [x] T-01 · work · 追踪现行发射路由和严格 proof，实现 ABI 保持的适配并验证真实发射与负控。AC-01。
- [x] T-02 · work · 运行受影响固定组及双平台最小复现，绑定版本和产物。AC-01、AC-02。
- [x] T-03 · work · 冻结提交与证据，准备 SD-01 和 OS-062 兼容组合交接。AC-01、AC-02。
- [x] T-04 · review · 独立复核，绑定提交及 Plan revision。依赖 T-03，AC-03。
- [x] T-05 · merge · 落地、规范沉淀、归档及回填 OS-062。依赖 T-04，AC-04。

## 9. 复审记录

- 2026-12-10 · stage: new · PLAN-1325 r1 · outcome: pass · next: work。用户已授权 ABI 保持的修复和双平台最小复现，OS-062 产品验收仍归该计划。
- 2026-12-10 · stage: work · V-01/V-02。Windows、Ubuntu WSL 各 3/3 通过。Windows 三例单跑 0.166、0.069、0.100 s，Linux 对应三例 0.232、0.144、0.309 s。分别覆盖伴生模块中的限定函数与 receiver、真实 inline API 布尔返回、严格校验对裸 bool 与坏包装的拒绝。测试日志 `{windows,linux}-cases.log`。
- 2026-12-10 · stage: work · V-03。两端从同一最小 Auto API 经生产共用 `transpile_handler_body_source_with_proofs` 发射，编译并执行生成代码。true、false、null、数值 2、字符串 "true"、无效 JSON 分别核验 int 以及 bool 谓词，Windows PE 与 Linux ELF 各通过 12/12。Windows 生成/编译/执行总墙钟 3.521 s，Linux 21.774 s，单独运行测试与编译分离。独立探针的返回表达式括号产生编译警告，行为断言通过。日志 `windows-minimal-2.log`、`linux-minimal.log`。
- 2026-12-10 · stage: work · OS-062 消费预检。用相同候选在 Windows 和 Linux 各检查 Notes `6479472` 的 72 个真实 API/伴生源单元，64 项通过，共有 6 份 `JsonValue.as_bool` 签名证明。两端余 8 项同错（5 个 `http.post_bearer` 异步/发射模式不匹配，`assets/db` 的 `str` 与 `repository` 的 `tag` 解析）。本预检直接调用生成/装配入口，范围止于源码生成。日志 `{windows,linux}-notes-backend-preflight.log`。
- 2026-12-10 · stage: work · Windows 固定组 `cargo t auto-stdlib-assembly auto-generation-core` 在候选 `6615fcfe1334bc47a21502fd51dc8120e02b6612` 上通过。装配 40/40，准备与发现合计 112.173 s，执行 4.642 s。生成核心 48/48，准备与发现合计 76.727 s，执行 1.892 s。两组均无排除，清理未分测。命令总墙钟 196.331 s，机器占用另等 204 s。收据 `windows-fixed/results.json`。
- 2026-12-10 · stage: work · outcome: execution_done · code commit `6615fcfe1334bc47a21502fd51dc8120e02b6612` · next: independent review。SD-01 待复核。OS-062 原 SDK 已回移相同值接收者适配 `38ad29b55e`，Notes Linux 严格后端预检 72/72，30 份证明。Notes `565cb09` 将布尔消费显式保持为 0/1 比较。该依赖集成和产品双格由 OS-062 继续。
- 2026-12-12 · stage: review · PLAN-1325 r1 · scope: final · outcome: pass · reviewed_commit：master `b3c0f43715`（落地身份），非分支提交 `6615fcfe13` · reviewer：ZCode 独立会话（非实施会话；Windows 单平台，Linux 腿本次未重放，沿用上方 12-10 开发验证记录，按 2026-11-14 裁定不在 Windows 环境执行）。
  - 落地身份核实：分支 `6615fcfe13` 的四个代码文件已全部在 master，由 PLAN-1329 提交 `b3c0f43715` 以同源候选 `d09e596c1c` 带入。逐文件比对无缺失；`web_lib.rs` 中模块限定的类型推断在 master 为超集臂（`"as_bool" | "as_int" | "len" => I64`）；测试文件 master 为超集（多 1 例）。直接合并分支只会产生 3 个冲突（`web_lib.rs`、测试文件、计划文件）且不引入新代码，故分支不合并。
  - AC-01/V-01、V-02：`cargo test -p auto-generation-core --test json_as_bool_abi` 在 master `bb030364e4` 上 4/4 通过，0.31 s，无排除（编译 1 m 26 s）。断言实读：三处 0/1 投影、仅 bool 上下文一处 `!= 0`、两份 `JsonValue.as_bool` 为 `SignatureChecked`；裸 bool 与 `{ 2 }` 坏包装在 Embedded/Standalone 两运行时分别拒绝。
  - AC-01 装配面：`cargo t auto-stdlib-assembly` 在 master `bb030364e4` 上 PASS，命令墙钟 18.3 s（热缓存），无排除。
  - AC-02/V-03：双平台真实产物执行沿用 12-10 记录（Windows、Linux 各 12/12），本次未重放。
  - SD-01：`backend-assembly.md` 原把 `as_bool` 列为“已证漂移、一致拒绝”，与落地行为相反，PLAN-1329 未沉淀。本次改写为只接受验证过的 0/1 适配，裸 bool 与坏包装继续拒绝。`supersedes_spec_components` 即该文件，无新增组件。
  - 遗漏/延后扫描：无 workaround。§10 两项（OS-062 legacy 组合与 PLAN-1320 后组合的消费路径、产品端 Windows 与 NixOS 前置）归 OS-062，不在本计划内关闭。
  - 健康检查：`ace-a2x-rust` 3 条、`ace-core` 26 条 dead_code 警告为 master 既有，不在本计划改动行内；本计划代码无新增警告、无调试输出。
- 2026-12-12 · stage: merge · outcome: archived。SD-01 已沉淀到 `docs/specs/stdlib/design/backend-assembly.md`。AC-04 的 OS-062 回填由 PLAN-1329 完成（1329 §9 记录同源候选与 OS 固定回移进入其组合，并作为其 `depends_on`），本计划不再向 auto-os 写入。收尾删除：worktree `C:/Users/zhaop/.codex/worktrees/lang-1325/auto-lang`（先过 `wt-guard.ps1`；其未提交的计划文件改动已全部在 master）与分支 `codex/plan-1325-dev`（Git 视角未合并，按内容已落地删除）；`D:/autostack/plan-artifacts/plan-1325/`（13098 个文件，4.06 GB，38 个顶层项，无 reparse point、无进程占用；主体为 `target-windows`/`target-linux` 构建中间产物及双平台探针日志，日志结论已折入上方记录）整目录删除，无具名持有。

## 10. 待澄清事项

OS-062 原锁定的 legacy 组合与 PLAN-1320 后组合的消费路径须在接回时核实。产品端 Windows 模式及干净 NixOS 安装前置保持原合同。
