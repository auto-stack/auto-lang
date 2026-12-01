---
plan_id: PLAN-1179
status: archived
feature_name: ACE Linux AV 交互 REPL 与持续验证
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-01
plan_revision: 1
current_step: 4
total_steps: 4
depends_on: [PLAN-970, PLAN-1061]
supersedes_spec_components: [docs/specs/ace-migration/m2-sessions.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, ace-migration]
---

# PLAN-1179 · ACE Linux AV 交互 REPL 与持续验证

## 0. 变更摘要

2026-12-01 r1。将独立的 `av-repl` 交付到 Aunix。此后 Windows 交叉构建包携带同一入口及原生回归。

## 1. 目标

Aunix 用户运行 `./av-repl`，可逐行输入现有 ACE 会话支持的 int/bool 表达式、语句及单行定义。跨行保留同一会话，可以查看变量、重置或退出，错误后可继续求值。管道输入可用于回归。首版沿 970 的类型边界。AutoMan 整体 CLI 切换、标准库齐平、FFI 与图形由原路线承接。

## 2. 架构方案

将 970 的中立会话契约和已实现的 AV 会话宿主分别移到可移植库，由原公开模块路径重导出。Linux 二进制与原 Windows 宿主共享 970 的实现和进程内接口。新的 1061 交付包将二进制写入清单，由原生验收入口启动真实进程。

## 3. 技术栈

Rust/Cargo、Windows Zig 的 `x86_64-unknown-linux-musl` 调试构建、SCP、Aunix 原生执行。实施树 `D:/autostack/.wt/lang-1179/auto-lang`，分支 `plan-1179-dev`。Windows 材料在 `D:/autostack/plan-artifacts/plan-1179/`。用户可运行的上传包独立保留在 Aunix 的计划上传区。

## 4. 需求分析与背景调查

用户请求增加直接启动的 AV REPL、上传以供试用，并将其实跑用例纳入后续包。取材 `7b0e43b2a65e11f59754d3b7e5b19de487ebda93`。已读 [总览](../specs/overview.md)、[ACE 会话](../specs/ace-migration/m2-sessions.md)、[Linux 专组](../specs/auto-test-case/ace-linux-suite.md)。`crates/auto-lang-ace-host/src/lib.rs` 的 Windows crate 门来自 FFI 宿主，`session_bridge.rs` 的依赖是 AV、会话协议及通用 Rust 库。中立会话注册表在 `crates/auto-lang-core/src/ace_session.rs`，引用者含语言宿主、daemon、MCP。AutoMan 当前默认 BigVM 保持原交付归属。

## 5. 详细设计

`av-repl` 在 TTY 打印提示并刷新；管道模式只打印值与显式命令结果。空行跳过，EOF 和 `:quit` 关闭会话，`:vars`、`:reset` 调原接口。求值失败向 stderr 打印具名诊断并继续，宿主初始化与 I/O 失败非零退出。包的新清单版本要求 REPL，沿用 ACE workspace 锁身份，旧交付包可按原规则执行原用例。新包的完整测试附带最小多行脚本，并有可单独运行的 `--stage repl`。

### 规范增量

| ID | 操作 | 规范 | 改动 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-sessions.md | 新增独立 CLI、共享宿主和实跑的 Linux 范围 | AC-01 |
| SD-02 | modify | docs/specs/auto-test-case/ace-linux-suite.md | 加入新包 REPL、启动和回归 | AC-02 |

## 6. 测试设计

- V-01。通过实际 REPL 进程执行算术、布尔、跨行变量、坏输入后恢复、重置与退出。独立预期检查 stdout、stderr、进程终态；PTY 另验启动提示与连续输入。
- V-02。用冻结源码交叉构建、核传输摘要和 ELF、在 Aunix 校验新包。跑 REPL、原四路 Hello、原 11 项测试；验证旧清单可走原模式，并核对替换/缺失 REPL 的拒绝。
- V-03。定向执行原 970 会话和 daemon/MCP 相关 Windows 门。核实现为同一来源、模块重导出身份及锁文件变动。

## 7. 验收标准

- AC-01 `work`。Aunix 真实 AV REPL 满足 V-01，AutoMan 无参数入口由其原计划处理，原 970 宿主的类型和身份一致。
- AC-02 `work`。交付脚本与新包长效验证满足 V-02，Aunix 保留用户可执行包。
- AC-03 `review`。绑定冻结提交、执行证据及 SD-01/02，核 Windows 消费者保持和 Linux 真实使用。
- AC-04 `merge`。合入、规范、归档与临时材料处理；保留用户点名的 Aunix 可执行包。

## 8. 执行步骤

- [x] T-01 复用会话契约与宿主，实现 av-repl。owner_stage `work`，V-01/03，AC-01。
- [x] T-02 更新交付包与回归，Aunix 上传实测。owner_stage `work`，依赖 T-01，V-01/02，AC-02。
- [x] T-03 复审冻结交付与 Spec 增量。owner_stage `review`，依赖 T-02，AC-03。
- [x] T-04 合入归档和材料对账。owner_stage `merge`，依赖 T-03，AC-04。

## 9. 复审记录

2026-12-01，`stage: new`，`outcome: pass`，`next: work / T-01`。用户授权增加 REPL、上传到 Aunix，并使后续交付包常态携带及执行回归；初始取材仅静态读取。

2026-12-01，`stage: work`，冻结提交 `8fa8a10d2d1eebf17bd0c99c197bbeb94797dc92`。Windows `t970_sessions` 12/12、`t970_consumers` 3/3、会话契约 5/5、会话宿主单测 1/1。Windows 进程重放取得 14、42、true、错误后 42 并正常清空。交叉构建首次复现 1147 的 Win32 文件发布方法未按平台隔离，五处 win32 解析失败。以与邻接方法一致的 Windows 编译条件恢复 Linux 构建，Windows 实现保留。

2026-12-01，`stage: review`，`review_scope: final`，`outcome: pass`。`reviewed_commit: 8fa8a10d2d1eebf17bd0c99c197bbeb94797dc92`。复审在实施会话内由冻结产物和版本差异重建。原会话契约和会话宿主除 crate 路径外逐字一致，原入口重导出同一注册表。核验了 SD-01/02、格式和引用。Aunix 实际 PTY 验提示符、跨行求值、重置、退出；管道回归 2/2、原生组 11/11、同源 Hello 4/4，工作目录零残留。独立拒绝移除和替换 REPL 两种交付缺口，先拒绝再写输出。新版驱动对已有 /1 包复跑 4/4 和 11/11，REPL 模式具名拒绝。Windows `infra-fixed` 在当前进程禁用无关 Git 注入配置后为 PASS。Aunix 用户试用包 `/home/visus/plan-artifacts/plan-1061/bundle-av-repl-20261201`，清单 SHA-256 `f466e5391f54afb5310c02de6841f3d40e61332b0361e7cfded4ac7ce06f63e3`，av-repl SHA-256 `67c3668aea3760797d6a159bee5c578cf05e16aafc8f9ec1b9509952d3f8d7a2`。当前挂起仅合入与清理。

2026-12-01，`stage: merge`，`outcome: pass`，`landed: e86394f690d0e163062c8ad1f1dff30ba147c52d`。主线与冻结复审的 20 个路径完全一致，含两份 canonical Specs。两检出和分支经 guard 后移除，Windows 的 plan-1179 实施材料移入回收站。Aunix 用户试用包与通过的复跑收据保留在既有 plan-1061 发布目录。1179 无十倍编号或独立路线里程碑触发。

## 10. 待澄清事项

以既有 970 会话支持域为首版，不改变平台阶段次序。多行编辑器或统一 AutoMan 交互入口按未来产品合同推进。

