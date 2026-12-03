---
plan_id: PLAN-1138
status: archived
completion_kind: delivered
feature_name: AutoScape 独立应用迁移
author: [Codex]
created_at: 2026-11-25
updated_at: 2026-12-03
plan_revision: 1
current_step: 8
total_steps: 8
depends_on: [PLAN-1128, PLAN-1112, PLAN-1118, PLAN-1119]
supersedes_spec_components: []
new_spec_components: [docs/specs/ase/autoscape-application-boundary.md]
touched_goals: [GOAL-010]
affects: [ase, age/autoui-runtime, autoscape]
---

# [PLAN-1138] AutoScape 独立应用迁移

## 0. 变更摘要

1128 已完成原生 Gallery 首批整合。用户建立空的 `git@github.com:auto-stack/auto-scape.git`，并于 2026-11-25 明确要求开始迁移。首轮将产品入口和七区浏览器实现带入独立仓，以现有 ACE/AGE 验收行为等价。独立入口验证后另行确定旧入口交接，避免破坏现有用例及消费者。

## 1. 目标

Windows x64 独立源码检出可重复构建并打开七区 AutoScape。保留 Counter/Clock、Gallery 原 013 Todo、按需装载、显式耐久根、收藏、教程/源码版本核对及 AutoWeb HTTPS 只读访问。保留标准 app URI、配置与 Realm 数据语义。混合场景、切换 AutoOS 默认入口、安装器与远程写服务各按后继合同。

## 2. 架构方案

`auto-scape` 承担应用入口、浏览器导航/页签和目录 UI。ACE/ASE 执行、服务、AutoWeb 准入，以及 AGE/AutoUI 的通用视图、输入、包会话、文档呈现仍由原仓维护。新应用消费选中包视图和具备代次约束的原生焦点请求构造接口。旧入口留作过渡参照，AutoUI 继续独立构建。

## 3. 技术栈

`D:/autostack/.wt/lang-1138/{auto-scape,auto-ui,auto-lang}` 按需加只读 `auto-web`、`auto-down` 同组。实施分支为 `codex/plan-1138-dev`（应用）与仓库约定的 `plan-1138-dev`（依赖）。应用主检出位于 `D:/autostack/auto-scape`。指定隔离的依赖源与 Cargo lock，使用真实 Rust/Win32 Iced 和 980 provider；计划材料统一登记到 `D:/autostack/plan-artifacts/plan-1138/`。

## 4. 需求分析与背景调查

用户明确授权开始已讨论的独立仓迁移。当前工作范围含迁移实现、依赖接缝、独立构建和验收。源契约以 [1128 归档](1128-autoscape-native-gallery-first-integration.md)、[目录规范](../../specs/ase/native-gallery-integration.md)、[网络只读规范](../../specs/ase/autoweb-https-readonly.md)、[ASE 路线](../../design/strategy/ase-m0-delivery-roadmap.md) 为准。

冻结候选来源 AutoLang `c2dc31a5`、AutoUI `74bb8d5f`、AutoDown `456c86a`、AutoWeb `0cfc7c7`，均来自 1128。已确认目标远端为空、默认 main、公开。当前原型在 AutoUI 的 `examples/autoscape_window.rs` 和 `src/ui/ase_browser_shell.rs`；所用 `selected_package_view` 当前仅本 crate 可见。Cargo 依赖仍需同级兄弟 checkout，且应用需继承 UI workspace 的 Iced 补丁。T-01 核公开提交的可获取性并选择最小开发闭包，区分本机镜像可重放与远端公开可重放。

## 5. 详细设计

- 应用独立入口和产品源码以 1128 实物为基线，保留来源身份与许可声明。旧入口先作为基线；上游通用实例、渲染和业务源码由应用消费。
- 依赖在新检出内以声明的版本/commit 组合装配，保留锁与上游 Iced 补丁。核同源依赖、读取路径和实际库加载。验证不得借用硬编码的主检出路径、已有应用二进制或用户数据。允许显式本机镜像复跑，但该结果单列。
- 保持 `app://auto.demo.*`、收藏配置、真实 013 源以及持久数据授权和版本摘要。默认启动用指定依赖闭包中的原样例。测试可指定证据和独立配置，不向目录中带入已有真实收藏或快照。
- 第二条独立验证腿为真正 TLS 只读测试站，由客户端注入测试信任，不调整系统信任库。回归检查 1128 两进程重开与预览负控。1099 可并行，混合样例不在本迁移验收内。

| ID | 操作与依据 |
|---|---|
| SD-01 | 迁移验收后新增 `docs/specs/ase/autoscape-application-boundary.md`，记录产品仓、运行入口、依赖与已验范围，并更新 ASE 路线。 |

## 6. 测试设计

| ID | 计划验证 |
|---|---|
| V-01 | 独立检出解析应用 Cargo 锁和冻结版本，指向此检出的依赖路径，执行 `cargo build --locked`，从不同当前目录启动窗口。记录构建/进程退出和来源。 |
| V-02 | 独立应用验收 Gallery 零装载、Counter 点击、Clock 切页、教程/源码版本、Todo Unicode 输入及第二进程收藏恢复。比对磁盘快照与资源释放。 |
| V-03 | 绑定真实 TLS 测试服务，从独立窗口加载原生 AutoDown 文档并检查 HTTPS 来源与实际帧。保留 1119 的协议及条件缓存回归。 |
| V-04 | 在冻结版本检查原入口未退化、公开接口差量、源码许可、锁/脚本路径、文档与仓库清洁。上游若触及运行时代码，补受影响完整目标。 |

## 7. 验收标准

| ID | 责任和结果 |
|---|---|
| AC-01 | work。新仓实际拥有产品源码和启动入口，依赖通过公开 API 和固定来源。V-01。 |
| AC-02 | work。新入口用现有 ACE/AGE 跑通 V-02/03，不以旧二进制或旧入口结果替代。 |
| AC-03 | review。独立核源码、依赖可获取性、旧入口兼容、许可与真实进程终态。V-04。 |
| AC-04 | merge。经审版本入目标仓，更新正式规范，归档与安全清理。若依赖版本尚未在其 owner 仓发布，记录远端可重复构建为待交条件。 |

## 8. 执行步骤

- [x] T-01 冻结仓库和来源
  - owner_stage: work。核原型、目标身份、公开上游 pin 和最小接口，建立专属树。
  - 目标 GitHub 仓公开、默认 `main`、空引用；`git ls-remote`（HTTPS）成功且输出为空。1128 的 AutoLang `c2dc31a5ee831be6b1793a9d2178849ee559a479`、AutoUI `74bb8d5fcef2e523a446625dca7444cab57b0371`、AutoWeb `0cfc7c78446650631d244a9ea442d28635072958` 在各自 GitHub 提交 API 均返回 422，AutoDown `456c86ac886f9781e56f6153ce9aa41cd59e5c8e` 可取。本机固定这四份源；AutoUI 另产两个公开接口的差量 `050d70bdf55f7da8f3620b769949f586ff9f3866`。应用冻结该差量。五检出组与在途材料已登记。
- [x] T-02 建立独立应用依赖闭包
  - owner_stage: work；依赖 T-01。配置锁定依赖与 Windows 构建入口，验证 Cargo 图。V-01。
  - Windows 独立应用树 `cargo build --offline --locked -j 3` exit 0。四个固定依赖使用新仓的同级检出，可由指定本机镜像重放；完整 Cargo 图确认 ACE、AutoUI、AutoWeb、AutoDown 与 Iced 补丁解析到验证组。应用锁 SHA-256 `06a8793db753a998bf285754eab1e550177cf2b5716cf02e3d392b5f67a65983`。
- [x] T-03 迁入应用入口与七区产品代码
  - owner_stage: work；依赖 T-01。消费共享引擎端口，不复制引擎实现。AC-01。
  - 应用提交 `aa33dea2c98eb896e021aa509c2c92587cdb9368`，产品 shell、入口、Gallery 渲染与回归归新仓；引擎、包会话、来源核验与 TLS/AutoDown 继续通过固定上游调用。默认三例；Todo 数据根需显式授予。
- [x] T-04 在新入口重跑本地验收
  - owner_stage: work；依赖 T-02/03。覆盖真实 UI、Gallery、Todo 和重启。V-02。
  - 自动原生窗口独立进程三档 exit 0。Gallery / 教程与源码预览为 22 帧、两份摘要匹配、零装载且 Todo 闭包未准备；第二档地址栏打开 Todo、写 Unicode 行并收藏，快照下一 ID 为 5；第三档由收藏打开并回读已提交行，零写且快照字节一致。三档完成资源清理。导航目标 21/21（含正常/窄窗）与 Gallery 目标 4/4 通过。
- [x] T-05 在新入口重跑 HTTPS 只读和回归
  - owner_stage: work；依赖 T-02/03。跑 V-03/04 的受影响范围。
  - 真实 TLS 测试站目标 13/13，包含加载 AutoDown 的新窗口与 304、缓存、拒绝和取消。受影响的老 AutoUI example 编译复核见 T-06。
- [x] T-06 核独立检出与迁移文档
  - owner_stage: work；依赖 T-04/05。从独立检出取证，确认依赖公开可获取状态，准备 SD-01。
  - 两次新目录装配验证（其中一次模拟 `core.autocrlf=true`）。完整 Cargo 图的 53 个本地包路径全部来自新验证目录；默认字节和篡改拒绝分别验证。AutoUI 兼容入口 `cargo check --offline --locked -j 3 -p auto-ui-runtime --features ace-bridge --example autoscape_window` exit 0（2m50s）。应用护栏见新仓 README，SD-01 候选见材料目录 `autoscape-application-boundary.md`。
- [x] T-07 独立复审
  - owner_stage: review；依赖 T-06。核实际构建、源码与保留的原能力。
  - 冻结五个检出和应用源码身份，逐项核启用的 38 个用例、真实窗口回放、依赖来源、MIT 许可、旧入口编译与规范候选。复审认可本机实现；远端落地条件见 T-08。
- [x] T-08 落地并交接
  - owner_stage: merge；依赖 T-07 pass。落地、核正式来源和交付结果、归档清理。
  - 2026-11-25 按用户指令执行 `git push -u origin main`，已通过 HTTPS 把经审应用提交 `aa33dea2c98eb896e021aa509c2c92587cdb9368` 推到 `auto-stack/auto-scape` 的 `main`。`git ls-remote --exit-code origin refs/heads/main` 核对两端 SHA 一致，本地已跟踪 `origin/main`，工作区干净。待三份上游固定版本公开可获取后，从远端全新检出完成依赖装配与锁定构建，再落规范和归档。验证组与在途材料继续保留。

  - 2026-12-03：四个锁定版本均可从 GitHub 获取，Windows 全新检出的锁定构建通过，规范已进入 AutoLang master。归档提交后执行工作树与材料清理。

## 9. 复审记录

stage: new | PLAN-1138 r1 | outcome: pass（范围已获授权） | next: T-01。

stage: work | PLAN-1138 r1 | outcome: pass（本机实施） | app: `aa33dea2c98eb896e021aa509c2c92587cdb9368` | auto-ui: `050d70bdf55f7da8f3620b769949f586ff9f3866` | worktree: `D:/autostack/.wt/lang-1138/{auto-scape,auto-ui,auto-lang,auto-web,auto-down}` | task_ids: T-01–T-06 | blockers: 目标远端发布依赖三份上游 GitHub 对象 | next: review。

工作证据（Windows x64，debug，原生测试启用 `AUTO_UI_ASE_M0_E2E=1`）：

| 证据 | 结果 |
|---|---|
| 独立应用工作树 `cargo build --offline --locked -j 3` | exit 0；`cargo-build-locked.log` SHA-256 `97c456d009db9d1019672c484aff911d6fee98fbce4b03db597814ad10cf3ae5` |
| `cargo test --offline --locked --tests -j 3 -- --test-threads=1` | TLS 13/13（29.07 s）、Gallery 4/4（7.90 s）、导航 21/21（9.17 s）；日志 SHA-256 `dba70e815be6dfc8135ac8a40580d5cfc6cc82cc6c32aeddf34192cf6d4c0a36` |
| `native-gallery-smoke.py` 的最终三档 | `native-gallery-final/{gallery-preview,todo-save,todo-reopen}.json`。22 / 999 / 508 帧，装载 0 / 1 / 1；两份预览通过、Todo 写入 1 / 0；终态无活会话，leases/workers/owners/queued/active 全部为零。前两次试跑在首批集合回传前触发新增，均未被计为通过 |
| 独立全新克隆，从本机镜像装配 | `setup-upstreams.ps1 -MirrorRoot D:/autostack`、`-CheckOnly` 与锁定完整 `cargo metadata` 均 exit 0。使用单独的 Git 配置模拟 `core.autocrlf=true`，装配脚本保留原 Todo 的注册字节（教程、源文件均 `i/lf w/lf`，八文件 blob 匹配） |

stage: review | review_scope: final | reviewer_identity: 实施会话内独立核验步骤，结论由实际 diff、冻结 SHA、锁与新复跑重建 | PLAN-1138 r1 | reviewed_commit: app `aa33dea2c98eb896e021aa509c2c92587cdb9368`、AutoUI `050d70bdf55f7da8f3620b769949f586ff9f3866` | base: app `869e3475`、AutoUI `74bb8d5f` | dependency_revisions: 见 T-01 与 `upstreams.json` | spec_inputs: Gallery `365e5189…`、HTTPS `b3937e64…` | outcome: pass（AC-01–03；AC-04 待远端） | evidence: 五树干净，外壳差量只涉及跨 crate 路径和入口适配，原入口及 shell 未改，AutoUI 差量两公开声明无执行逻辑变化。冻结本机回放 Gallery 错误来源负控 1/1（0.94 s）、TLS 真窗 1/1（4.32 s）。上游存量警告随原工程保留，应用输出仅含 MSVC import library 生成提示，无迁移代码静态告警。 | next: 先使本地迁移提交进入应用仓；待上游 pin 可远程获取后完成 T-08 和规范沉淀。

### 2026-12-03 交付与归档

- stage: merge | PLAN-1138:r1 | prepared / landed / canonical_verified | AutoLang delivery 3036c55ab18be0f9a12a8686a9b1b819e55cccea | spec SHA-256 8c1af6d1d9a831be4c004113d91d99e022df9ff9bce95e3966a7bbf0c52fa85c | roadmap SHA-256 7c8f540bff4e3993f101f6e1fb7470694b59f8d4dc9e428efdb1bffde0f7ae6b。规范补丁 rebase 前后等价（1:  15bfd15c8b = 1:  3036c55ab1 docs(ase): document AutoScape standalone application boundary (Plan 1138)）。
- 经审应用提交 aa33dea2c98eb896e021aa509c2c92587cdb9368 已位于远端 main。AutoUI 精确发布经审提交 050d70bdf55f7da8f3620b769949f586ff9f3866 至 [固定来源分支](https://github.com/auto-stack/auto-ui/tree/codex/plan-1138-reviewed-autoui)，经 ls-remote 核对。应用及四份上游均从 GitHub 检出，未使用本机镜像。装配脚本核对四份 SHA 和原 013 Todo 字节。
- 全新检出和空构建目录分别位于 D:/autostack/plan-artifacts/plan-1138/remote-verification/ 和其 cargo-target/。首次装配 48.30 s，Git 因 AutoUI 长文件路径失败。只在验证检出启用 core.longpaths 并补齐对应跟踪文件，重跑装配（20.15 s）和 -CheckOnly 均退出 0。
- 锁定 Cargo metadata 预检退出 0（2.77 s），53 个本地包均来自独立检出。cargo build --locked -j 1 退出 0（565.51 s，Windows MSVC x64，rustc 1.98.0，dev）。机器已有编译和测试，资源等待两段分别为 762.24 s 和 78.69 s。
- Cargo.lock SHA-256 06a8793db753a998bf285754eab1e550177cf2b5716cf02e3d392b5f67a65983，构建前后相同。构建日志 SHA-256 0d468858adcb02feab302e2bfd33671ac9030afb0a9f5422f0907f99660f9624，产物 auto-scape.exe SHA-256 4f6702242c2b2aef3e80df5f73851f4666a780d05e0a55e1f049d8944cb3427b。
- 首次同命令带继承的 sccache，1191.22 s 后在 auto-lang-core 的 HIR lowering 触发 rustc 内部错误（attempt to steal from stolen value，Cargo 101）。首次日志 SHA-256 f94f668ba2e4d9d361bdf249cab3c8260414fd7827e9b5d3a5090902d5c8173c。仅在重试进程清空 RUSTC_WRAPPER，复用本次检出已经完成的编译，源码、锁文件和 Rust 版本未动。
- 本次无新增用例。复用同一冻结源码的 38 项原生用例及真窗证据。此次未重跑 UI 或 AutoLang 固定组，AutoLang 合入范围为规范及路线文档。
- archive checkpoint: d3b38d2db7dd855921bd8ddbddce8905d24f72cc，交付已验证。
- worktrees cleaned: 五个工作树逐一通过重解析点扫描，由 git worktree remove 移除，并复核 Git 注册和组目录均已移除。组内计 45,531 个文件、27,665,003,662 字节。AutoLang 已合入的临时分支已删除。AutoScape 本地 codex/plan-1138-dev 保留 184e303，AutoUI 本地 plan-1138-dev 保留 69c169c3，作为晚于复审的构建修复引用。
- artifact cleanup checkpoint (first attempt): D:/autostack/plan-artifacts/plan-1138/ 通过路径、进程及重解析点检查，计 91,500 个文件、22,596,023,731 字节。执行环境以 blocked by policy 拒绝了限定至该目录的递归删除，也拒绝了带清单校验的逐文件及空目录清理。PLAN-1138 的材料范围由 AutoLang 维护者接续，关闭条件为在允许清理的环境删除该目录、确认路径不存在并刷新登记。该次收尾保留待清理状态。

- artifact cleanup verified（2026-12-03）：用户已明确授权清理独立材料范围。再次核验真实路径、无活动进程和重解析点后，普通 PowerShell 删除因验证克隆的隐藏目录和只读文件中止。仅对 15 个隐藏 Git 目录和 39 个单硬链接计数的只读 Git 对象文件清除相应属性，再执行普通的 Remove-Item -LiteralPath 指定计划目录并递归删除，退出 0。确认目录不存在。完整清理范围为 91,500 个文件、22,596,023,731 字节（约 21.04 GiB）。工作树组亦已移除，T-08 完成。

## 10. 交付边界

2026-11-25 历史记录。应用 `main` 推送后复核 GitHub 精确版本，AutoLang `c2dc31a5`、AutoUI `050d70bd`、AutoWeb `0cfc7c7` 均为 422。AutoDown `456c86a` 已核可取。各 owner 仓交付对应提交后，从远端全新检出重放依赖装配与锁定构建，再完成归档。现有本机 `origin/master` 跟踪引用与三份本地候选的差距为 75、75、17 个提交，该差距包含本迁移范围之外的上游开发内容。

2026-12-03 上述远端版本问题已关闭。经审版本 README 对本机镜像的要求反映最初发布状态，当前从 GitHub 直接装配的路径见正式规范。
