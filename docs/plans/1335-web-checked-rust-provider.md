---
plan_id: PLAN-1335
status: executing
feature_name: 生成 HTTP 服务装配受检 Rust provider
author: [Codex]
created_at: 2026-12-11
updated_at: 2026-12-11
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-web/project.md]
new_spec_components: []
touched_goals: []
affects: [auto-web, auto-a2r, auto-abi]
depends_on: [PLAN-890, PLAN-1247]
current_step: 0
total_steps: 5
---

# [PLAN-1335] 生成 HTTP 服务装配受检 Rust provider

## 0. 变更摘要

把项目根的受检 Rust provider 接入 AutoWeb 的 Rust HTTP 装配，从模块调用解析贯通 Cargo 链接、冷启动和可重定位服务。AutoWeb 主责，AutoLang 提供共享准入及发射能力。

## 1. 目标

- 原样 Reader 前置夹具使用项目根的 f0_text.rs，authority.at 声明 use.rs f0_text，api.at 通过同包 inspect 调用。生成、链接、冷启动后返回 HTTP 200 和 JSON 4。
- 检验 provider 编辑、缺失和不匹配的接线及产物新鲜度。导出的服务在独立目录能够构建并运行。

## 2. 架构方案

AutoLang 从带注解源码导出已准入签名、ABI 调用桥与产物计划。AutoWeb 采集实际后端模块输入，复用一次发射取得 Rust 和引用证明，将链接与随程序分发的相对路径纳入生成成员和收据。沿用 PLAN-890 依赖方向，auto-web-contract 保持纯合同，语言生成载体只暴露所需接口。

## 3. 技术栈

既有 ACE 源前端、AutoLang Rust provider 导入及 ABI shim、auto-generation-core、Cargo、Windows MSVC、AutoWeb Rust/Axum 生成与 PLAN-1006 导出入口。

## 4. 需求分析与背景调查

- 用户 2026-12-11 明确授权独立立项、AutoWeb/AutoLang 实施与 work 验收，授权止于 work。独立复审、合入、归档、清理和远端发布留待后续授权。
- [Design50](../design/50-autoweb-service-framework-and-repo-boundaries.md) 及 [PLAN-890](archive/890-auto-web-independent-repository-delivery.md) 定义依赖、真实消费和分发边界。Reader-012 的失败/对照是前置需求证据。PDF 产品提取器由 Reader 后续单独消费。
- 复现基线 AutoWeb 2db8094893d6cba4cddd8be0d08c0d68bfed9e9a，已经含作用域修复。AutoLang ffd00fa936 配套发射。AutoDown 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207 作为固定兄弟依赖。实施采用上述配对基线以重放原始失败。
- 案例报告中的未定义函数出自发射器。普通 A2R worker 的包分支未带已准入 provider；PLAN-1247 提供显式包绑定入口。读取 ABI/构建能力，不以拉起 worker 或改 Reader 源绕过 Web 发射。

## 5. 详细设计

- 首验 Windows MSVC 与单个项目级受检 Rust provider。模块 AST 决定导入，作用域中的签名来自准入事实。缺失、声明身份、目标、ABI 签名或冲突在生成阶段具名失败。无 provider 的原有路径保留。
- API/伴生模块的验证和写出使用同一份发射输入与结果，provider 源与契约及链接输入可校验。验证路径保持只读。生成成员携带可重定位链接和运行资源，冷启动在清理环境中以真实请求验证。
- 受检桥范围以原样 fixture 所需的同步借用 UTF-8 输入及整数返回为最低门槛。保守拒绝当前 Web 发射未覆盖的 ABI 形状。Reader 产品提取器的第三方依赖与实际数据形状留待后续消费验证。

### 规范增量

- SD-01 目标 docs/specs/auto-web/project.md。现有受检 HTTP 发射不装配项目级 Rust provider。交付后声明语法、模块作用域、晋级诊断和发射边界依 AC-01/02。
- SD-02 同文件。生成收据和可重定位服务增添受检 provider 构建与运行输入，依 AC-03。正式发布规格由后续合入确认。

## 6. 测试设计

| 用例 | 入口和断言 |
| --- | --- |
| V-01 | AutoWeb generate_api，原样四文件。真实 Cargo build 后直接执行服务，GET /api/probe?text=book 得 200 / JSON 4。 |
| V-02 | 只改 provider 函数体为原长度加 37。旧生成收据不新鲜，重新生成和构建，HTTP 返回 41，证明请求执行 provider。 |
| V-03 | 缺 f0_text.rs、头部 provider 身份不符、注解签名与源码不符。生成具名拒绝，首次失败无有效生成收据，不复用陈旧产物。 |
| V-04 | AutoWeb export_rust_service。迁到独立目录，清洁环境用导出的锁和依赖构建，直接冷启并得到 200 / JSON 4。 |
| V-05 | 原纯 Auto 对照、Web 定向已有 HTTP 生成用例及受影响语言入口定向验证。保留原有能力和断言。 |

预先显式构建生成器和消费产物，记录冷构建及进程/HTTP 观察时长。使用明确的 dev/测试工作区，既有测试条件保持。原始日志与夹具探针留本地。

## 7. 验收标准

- AC-01（work） 原样 V-01 实际生成、链接与冷启动成功，真实 HTTP 有独立 oracle。
- AC-02（work） V-03 的缺失与不匹配提前具名拒绝；V-05 纯 Auto 和受影响消费继续通过。
- AC-03（work） V-02 编辑失效和 V-04 重定位冷启动通过。
- AC-04（review） 独立复核冻结双仓源码、发布输入、工作阶段证据和规范增量。待用户授权。
- AC-05（merge） 冻结合入组合、归档和受检清理。待用户授权。

## 8. 执行步骤

工作树组 C:/Users/zhaop/.codex/worktrees/lang-1335，兄弟 auto-web、auto-lang、auto-down。修改仓使用 codex/plan-1335-dev，auto-down 固定 detached。材料 D:/autostack/plan-artifacts/plan-1335。

- [ ] T-01（work）配对基线及工作树，确认正式 Web 入口和可复用语言发射接缝。
- [ ] T-02（work）实现受检符号、ABI 发射、生成成员链接和分发，覆盖 AC-01/02/03。
- [ ] T-03（work）执行 V-01～05，提交两仓 work 产出和 Markdown 核验摘要，暂停。
- [ ] T-04（review）独立复审，覆盖 AC-04。
- [ ] T-05（merge）最终门、归档及清理，覆盖 AC-05。

## 9. 复审记录

2026-12-11 · stage: new · PLAN-1335 r1 · outcome: pass · next: work。基线及授权见 §4。

## 10. 待澄清事项

无阻止 work 的决策。重定位链接形态和 scope 保持由 T-02 具体实现并实测。
