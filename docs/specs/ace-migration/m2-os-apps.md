# ace-migration: m2-os-apps — 通用嵌入、非桌面 consumer 与 OS 正式收据

> Status: **M2-A 切片（984/EMBED）已交付**（PLAN-984，T-01 冻结 + B-EMBED-I/V/R，
> 见 [PLAN-984](../../plans/984-ace-m2-os-apps.md) §5/§8/§9）。本文件是该包的规范
> 落点（SD-01/SD-PHASE/SD-DETAIL/SD-OS-WAVES 的 A 切片段；B 批次交付后补齐）。
> OS 桌面/28 App/双 Host 验收正文只在
> [auto-os/PLAN-064](../../../../auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md)——
> 本文件不复制 OS 产品规范，只登记本包覆盖核对与指针。

## M2-A 已验：通用嵌入 consumer（984/EMBED）

**身份**：仓外独立 consumer（`plan-artifacts/plan-984/embed-consumer`，path deps 仅
`auto-lang-core` + `auto-lang-ace-host` 两公开 crate，scope 内冷构建）+ 仓内永久
fixture（`crates/auto-lang-ace-host/tests/p984_embed.rs`，固定组 `ace-host`）+
978 候选 SDK 腿（`ac-build build|sdk|run|verify|restore`，脚本
`plan-artifacts/plan-984/run-sdk-legs.sh` 驱动）。平台 Windows x64
（ace-host crate Windows-only）。

| 面 | 已验事实 | 来源 |
|---|---|---|
| 宿主 boot 组合 | 单进程安装三公开面：969 桥（`install()` 幂等单例）、970 会话宿主（`install_session_host`，guard 持有/释放）、971-A 工程执行器（`install_ace_project_executor(project_host())` 同指针幂等）——真实嵌入序，非单面测试拼接 | p984_embed host-boot + consumer `boot` |
| 原多模块脚本 | **原** `stdlib/ace/std/{math,text}.at` 模块源（文件原样读取，SHA256 前16 math=`0fe2cfc94f75785d`/text=`9b86f97c9c639abb`）作 `std` 包模块，经 `run_ace_project` 跨包跑 entry；独立 oracle：square(7)×100+byte_len("Auto")=**4904**；原模块槽坏源诊断携带原身份 `std::math`，修复后同门复跑 | p984_embed stdlib 腿 + consumer `run-project` |
| 会话隔离 | 两会话各自携带表独立（x=11/x=22 无串）；Close 后同 id op=具名拒（`session/unknown`），幸存会话不受影响 | p984_embed session 腿 + consumer `sessions` |
| 权限/兼容门 | 具名拒+零 dispatch：`ace.grant/no-provider`（无 provider 授 grant）、`ace.capability/unsupported`（foreign 车道未冻结 cap）、`ace.provider/revoked`（revoke 后；readmit 为精确修复同门重开）、`ace.args|input/unsupported`（argv/stdin 车道）；teardown 后晚到调用=`HostFailure ace.provider/unknown`；每次拒后合法近邻仍跑 | p984_embed permission 腿 + consumer `deny`/`closed` |
| SDK 分发腿 | 隔离异根重定位运行（av-value=49，原 math 合同 oracle）；错 SDK 三负控：异目录=`m2build.recipe.missing`、单字节篡改=`m2build.recipe.integrity`、未声明夹带=`m2build.recipe.extra-file`；权限=错 per-run grant →`m2build.selection.authorization`；坏更新=工件更新+声明哈希更新而 pin 未重钉 →`m2build.selection.pin`（完好 required 子集**不**自动升级 pin）；全部负控后完体 SDK 复跑仍 49 | run-sdk-legs.sh 9 腿（plan §8 B-EMBED-V 收据） |

**边界（A 切片，非全包）**：原多模块材料=已交付域内的原 stdlib 模块（int/text-record
面）；产品级多模块工程（coder/sse/runtime 等含 str/env/fs/模板域）归 B 批次
（CODER/CODERS/SHELL/AI/EDIT）与 OS064，不在 A 切片宣称。SDK 工程模型=978 冻结的
单公共源（多源=具名拒 `m2build.project.multi-source`/`m2build.usage`，其 owner 为
978 域，本包不扩）。978 真工件 provider 调用腿（V-ID-RUN）仍按 D-978 债归
985 消费点；本切片 provider 走 967 F0 真构建（rustc cdylib）。969/978 既有收据
（e0_facade/t970/sdk_pack 等）按原身份复用，本切片新增的只是**实际仓外 consumer**
与组合合同。

## B 批次阶段收据（非 OS 产品全齐 + OS-064 在途，合同见 PLAN-984 §5）

984 全部 6 个非 OS 产品批次（`EMBED` / `SHELL` / `AI` / `EDIT` / `CODERS` / `CODER`）及两项非清单可达消费者子批次（`B-CLOSURE-BOOK` / `B-CLOSURE-ASHGUI`）均已通过独立只读复审并合入对应主线；`B-CLOSURE` 与 `T-05..T-07` 仅余 `auto-os/PLAN-064` 最终交付与 `UK-10`（`F-06 auto-gen`）用户裁定。

### 984/SHELL：AutoShell 脚本与结构化管道

承接方是 auto-shell 的 [PLAN-084](../../../../auto-shell/docs/plans/084-ace-av-script-pilot.md)（主线 `auto-shell@c302f3c`、`82/82 PASS`、`p984_embed` + `p1182_shell_language` `45/45 PASS`、`p984-embed-consumer` `5/5` 腿 PASS）。
本仓侧的交付有两件：[PLAN-1150](../../plans/archive/1150-ace-host-shell-callback-lane.md)，
即 [Design 62](../../design/62-ace-host-callback-lane.md) 的阶段 1——`shell.host/1`
内建目录与公开桥 `run_shell_script`；以及 [PLAN-1157](../../plans/archive/1157-ace-shell-host-state-carry.md)，
阶段 2 的状态携带内建 `state_save` 与类型化读取。已验接口见
[m2-host](m2-host.md#plan-1150shell-宿主内建shellhost1与公开桥)；状态携带内建见
[PLAN-1157 一节](m2-host.md#plan-1157状态携带内建shellhost1-的-state_save-与类型化读取)。

原脚本闭包、`try/catch` 与取消子进程回收尚未由 AV 验证。普通 Auto 车道上闭包值可用；
`try/catch` 能编译但接不住 `DivByZero` 陷阱。会话内的回调与 console 由阶段 1 的公开桥承载，
值跨运行携带由 PLAN-1157 承载；执行中取消的观察点已实测（回调在途时不被打破，打断子进程属宿主）。
逐项覆盖与未覆盖项见 auto-shell PLAN-084 §8.9（在案债务 `D-984-01..04`）。

### 984/AI：AutoAI CLI / Daemon 与沙箱隔离

- **落主来源**：`auto-ai@e7a00bd`（两轮独立复审 `R2 PASS`，零 blocker / 零 should-fix；`auto-lang` 零新代码改动；同步更新 `auto-ai/docs/specs/auto-ai-cli/shell-execution.md`）。
- **验证摘要**：`auto-ai-client` + `cli` + `daemon` + `ai-config` + `aictl` **180/180 PASS**；钉 `ash.exe@c302f3c` live 桥接 **12/12 PASS**；`p984_isolated_daemon` **3×3/3 PASS**（0 进程/临时文件泄漏）；9 种 `av` 宿主拒绝行全判 `Denied`；6 workspace 成员与 `Cargo.lock` 零旧 `auto-lang`/`auto-vm` 依赖。

### 984/EDIT：AutoEdit 独立 AutoUI 编辑器（F-05）

- **落主来源**：`auto-lang@9a144e2b81` + `auto-ui@253e117e` + `auto-edit@dcf2fad`（独立复审 `R2 PASS`，0 blocker / 0 should-fix；记录 `D-984-05/06`）。
- **验证摘要**：`auto-lang` **229/229 PASS**；`auto-ui` `base_defaults` **7/7 PASS**、`plan984_auto_edit` **3/3 PASS**（含 16/16 后端端点 merged+split 回环 HTTP）、`p984_standalone_auto_edit_full_desktop_and_a2vue` **1/1 PASS**（10 项全旅程 + 52MB 分页大文档 + Vue ACE 确定性 SFC 生成）；`auto-edit` `anchors.py --verify` + `render_table.py --check` PASS。

### 984/CODERS：Auto Code Rust（17 模块 A2R 冷构建与实跑）

- **落主来源**：`auto-lang@aef8fb7e5c` + `auto-code-rs@f537fdc`（独立复审 `ee78025a-d9a2-49f1-82ec-9d8b683285a4` **PASS**）。
- **验证摘要**：17 生产模块经 `AUTO_ACE_RUST=ace auto.exe rust main.at` 零 legacy 生成并 `rustc --edition 2021` 冷构建零错（`autocode_a2r.exe`）；`verify_t07.py` **5/5 腿 PASS**（Anthropic 3 轮工具闭环、OpenAI SSE、REPL 隔离持久化、V-06 坏源保旧、Rust 参考基线 **155/155 PASS**），并补充 OpenAI 轨两轮工具调用闭环实测 PASS。

### 984/CODER：AutoCoder（38 模块双入口 A2R 与 26 项业务验收）

- **落主来源**：`auto-coder@367db8b`（两轮独立复审 `R2 PASS`，0 blocker；记录 `D-984-07`）。
- **验证摘要**：38 生产模块完成 `std.*` 适配，主线 `auto rust coder/main.at` 与 `auto build` 双入口生成逐字节一致、冷构建零错误、业务验收 **26/26 PASS**、V-06 **3/3 PASS**。

### B-CLOSURE-BOOK 与 B-CLOSURE-ASHGUI（非清单可达消费者阶段交付）

- **`B-CLOSURE-BOOK`（`F-10 book`）**：`book@fe30cc9`（按 `SD-02` 选项 A 交付，独立复审 `b2dd1d94-ba64-419f-897a-096cbccffbbb` **PASS**）；彻底解耦旧 `auto-lang` 依赖，581 个 `main.at` 零改动；`ace_oracle` **6/6 PASS** + `listings` **78/78 active PASS**（950 ignored 具名处置）。
- **`B-CLOSURE-ASHGUI`（`F-13 ash-gui/ash-server`）**：`auto-shell@bcbada0` + `auto-lang@ff89f833ab`（独立复审 `719d4186-8186-4393-a06e-38efdee92ede` **PASS**）；`ash-server` **22/22 PASS**、`p1157_state_carry_bridge` **16/16 PASS**、`ace-core adapter` **15/15 PASS**、`auto-shell` **19/19 PASS**；`D-984-03` 仅余 `PLAN-986` 安装产物 GUI smoke 腿。

### OS-064 阶段指针（`auto-os@8767507`，76/103 在途）

- **已交付子项**：`auto-os@8767507` 阶段推进至 `76/103`（`apps.manifest` 29 活跃 + 1 已由 `PLAN-092` `19a2668` 退役合入 `013-todo` 的 `kanban` = 30；其中 `24` 项 `launch: "ace"` + `1` 项 `B-A29 auto-scape@33fb87a` 原生交付）。
- **已落主接收入账**：`B-A08 (028-launcher)` 已由 `auto-launcher@92ff75c` / `auto-os@74e4ff5` 正式交付（`tests/ace_acceptance.py` 2/2 PASS，独立复审 `18e01e2c` **PASS**），对应义务 `F-08` 闭合。
- **仍待 OS-064 完成**：剩余 4 个独立 App（`B-A02 auto-musk`、`B-A03 jade-garden`、`B-A10 jade-edit`、`B-A28 os-config`）及 `B-HOST` / `B-PROOF` / `B-ASSEMBLY` / `T-05..T-07`。
