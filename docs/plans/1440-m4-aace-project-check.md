---
plan_id: PLAN-1440
status: drafting
feature_name: "M4 · AACE 生成前端的只检查入口与跨文件诊断响应"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-23
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1440] M4 · AACE 生成前端的只检查入口与跨文件诊断响应

## 0. 变更摘要

把 [1431](../reports/plan-1431.md) 的工程诊断交给可独立启动的检查进程，让编辑器能够请求并读取未保存的工程快照。交给 LSP 的是可定位的结构化结果，接入编辑器由 UI 仓另案验收。

## 1. 目标

外部调用方可在不启动用户程序的条件下，提交同一工程的坏、好两版，分别收到精确的关联文件诊断和可发布的空结果。传输错误、检查失败和零诊断三者可区分。

## 2. 架构方案

Auto 负责从真实 `project_check` 结果投影诊断。宿主只负责版本化请求、隔离的快照目录、工具启动和响应解码。保持单请求单进程，可独立于 1443 的长寿命会话使用。先交研发接口与运行说明。

## 3. 技术栈

Auto 源模块、已锁生成包、ARM64 AV、Rust 进程驱动和独立解码测试。协议使用有长度边界、可转义的结构化记录。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-source-frontend.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../design/strategy/v06-m4-delivery-roadmap.md#closure)

`aac/source/project_diagnostics.at` 已有 `out_files`、九列诊断行、`snapshot_key` 和 `admit_result`。`tests/aac-syntax/tests/m4/editor_diagnostics.rs` 以测试驱动运行，`prepare-m4-project` 准备目录读取驱动。`crates/auto-host-runtime/src/ace_entry.rs` 的 `check_ace_project` 仍经 `crates/auto-lang-ace-host/src/project.rs` 服务既有 ACE 调用者，另有声明和测试发现职责。UI 的 `crates/auto-lsp/src/diagnostics.rs` 需要原始文件位置与文档版本。

**并行边界。** 只用普通工程。1430 的事件、1432 的对照、1443 的会话和 UI 的 URI、UTF-16 发布均在本案之外。只读已有测试装配及共享模块注册文件。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

## 5. 详细设计

1. 新增 `aac/source/check_response.at` 与 `aac/driver/project_check.at`，从实际文件表、源码、AST、原始行提取稳定字段。保留阶段、代码、来源、文件内半开字节区间、可用关联声明及无位置原因。校验文件边界和字符边界，支持合法 EOF 空区间。不得解析 `diagnostic_report` 或据错误字符串猜位置。
2. 新增 `tests/aac-syntax/examples/m4-project-check.rs` 作为可构建、可复制的独立命令。固定请求版本、请求号、包与入口、文件清单和原文字节、文档版本及打开代、配置与生成包身份。校验重复、越界、未知身份、缺件与限额，按请求物化私有快照，调用生成版，返回实际采用的身份。响应分隔日志，协议或工具失败不可被读成空成功。
3. 在材料目录由独立进程按运行说明调用产物，不依赖测试函数或 UI 编译测试包。接收方重新核整份快照、取消状态及受影响文件清单，只给有效版本发布或清空。明确未提供声明、测试发现、事件检查和通用编译，旧接口保持。

交付时在上述路线回填提交、已验证的调用者、剩余接入和两端差额，单独标明研发线与产品线的适用范围。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 测试内工程投影 → 生成版独立检查请求、响应和失败边界 | 编辑器需要核对原文和请求身份 | AC-01、AC-02 |

## 6. 测试设计

以下为 Spark Linux ARM64 待执行项。work 与 review 运行定向验证和受影响完整组，merge 按冻结差异核最终并集。记录实际输入、命令、首败、重放、发现与执行数、排除原因及耗时。空集、平台阻断和未执行均不计通过。

`cargo build --offline -p ace-aac-syntax-conformance --example m4-project-check`，`cargo test --offline -p ace-aac-syntax-conformance --example m4-project-check`，另从 `$P` 实跑产物的标准输入输出往返，再跑 `cargo t ace-aac-frontend ace-aac-incremental`。交接记录含实际产物、运行依赖和最小请求示例。

| ID | 输入与实际路径 | 独立预期和反控 |
|---|---|---|
| V-01 | 包 `ws` 的 `main.at` 导入 `ws.util.hello` 并调用，磁盘上 hello 返回 1，快照 `util.at` 为 `pub fn hello() int { return nosuch }`。再传 `UTIL_CJK` 和 CRLF | `bind.unresolved` 指向 `util.at` 的 `nosuch`，首例为 `[28,34)`。独立切片核中文及 emoji 后偏移和关联声明。磁盘文件不变，不执行 main |
| V-02 | 同请求改为返回 1。再送 EOF 不闭合、无位置行、转义内容、伪造文件号、坏区间、未知版本、截断响应 | 好版清空 util，语法错有独立码。无位置保留 `UNLOCATED`，坏帧拒收且不得清空。将文件号固定为入口须使 V-01 失败 |
| V-03 | 两次进程反序交付，中途只改 util 或关闭重开，再换配置、换生成包、取消、模拟工具非零退出 | 旧结果与失败均不发布、不清空，最新有效请求能恢复。移除依赖文件版本核对时反例必须抓住错误 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明外部进程消费真实未保存输入，精确区分诊断、清空与工具失败。
- AC-02 · work · V-03 证明接收方只接受同版有效结果，保留旧入口原有职责。
- AC-03 · review · 独立复核 AC-01、AC-02 的真实调用、负控和兼容边界，核格式、告警、遗漏与 SD-01。
- AC-04 · merge · 冻结复验通过，回填研发提交、适用平台、规范和交接结果，按仓规归档清理。

## 8. 执行步骤

确认后在 Spark 显式从含基线的 `aace-dev` 建 `plan-1440-dev` 专树 `~/.codex/worktrees/lang-1440/auto-lang`，记录实际起点和差额。跨仓用真实同级检出，禁用链接。登记 `P=~/autostack/plan-artifacts/plan-1440`，验证副本与输出仅放该目录。计划状态在 Spark `master` 维护。

- [ ] T-01 · work · 在新增 `tests/aac-syntax/examples/m4-project-check.rs` 定义最小调用、解码和独立切片预期，先记录当前驱动缺项。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，新增 `aac/source/check_response.at`、`aac/driver/project_check.at` 并接通命令，验证真实进程。V-01、V-02，AC-01。
- [ ] T-03 · work · 接 T-02，在同一示例补反序、缺件与失败恢复，并在新增 `docs/guides/m4-project-check.md` 交付运行说明。V-01～V-03、§6 固定组，AC-01、AC-02。
- [ ] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [ ] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，按 10 的倍数核对上次批量收据与本次覆盖，在主检出单实例执行到期的 `cargo t all`，区分产品与研发覆盖，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1440 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

## 10. 待澄清事项

若生成版缺少某类来源，语言仓负责人须先追溯原始行，确实无位置时显式交付无位置结果。若 UI 需要新增声明或测试发现能力，交宿主接入案评估，禁止借用旧结果冒充生成版。
