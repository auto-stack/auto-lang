# ace-migration: m2-os-apps — 通用嵌入、非桌面 consumer 与 OS 正式收据

> Status: **M2-A 切片（984/EMBED）与全部 B 批次（含 B-CLOSURE）已交付并通过独立复审**
> （PLAN-984，r20，23/25；T-06 归档与 T-07 清理为余项，见
> [PLAN-984](../../plans/archive/984-ace-m2-os-apps.md) §8/§9）。本文件是该包的规范落点
> （SD-01/SD-PHASE/SD-DETAIL/SD-OS-WAVES）。
> OS 桌面/28 App/双 Host 验收正文只在
> [auto-os/PLAN-064](../../../../auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md)——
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

## B 批次阶段收据（非 OS 产品全齐 + OS-064 已归档，合同见 PLAN-984 §5）

984 全部 6 个非 OS 产品批次（`EMBED` / `SHELL` / `AI` / `EDIT` / `CODERS` / `CODER`）及两项非清单可达消费者子批次（`B-CLOSURE-BOOK` / `B-CLOSURE-ASHGUI`）均已通过独立只读复审并合入对应主线；`auto-os/PLAN-064` 已归档（见下文「OS-064 归档收据」），`UK-10`（`F-06 auto-gen`）已由 [PLAN-1240](../../plans/archive/1240-ace-auto-gen-uk10-migration.md) 关闭。`B-CLOSURE` 的 I/V/R 三步与最终复审（T-05）均已通过（2026-12-06），结果见下节「B-CLOSURE 收口」。仍未闭合、但已有具名 owner 的只有两项：桌面 `shell/*.at` 的 **AC 车道**（`D-984-09` → `PLAN-986`，986 r17 已接收）与两行已交接的旧引擎可达（`D-984-10` → `987`，987 侧接收记录待补）。

### 984/SHELL：AutoShell 脚本与结构化管道

承接方是 auto-shell 的 [PLAN-084](../../../../auto-shell/docs/plans/archive/084-ace-av-script-pilot.md)（主线 `auto-shell@c302f3c`、`82/82 PASS`、`p984_embed` + `p1182_shell_language` `45/45 PASS`、`p984-embed-consumer` `5/5` 腿 PASS）。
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

### B-CLOSURE 收口（2026-12-06，PLAN-984 r18–r20；B-CLOSURE-R 与 T-05 独立复审均 PASS）

**对账范围与结论**：对 [PLAN-959](../../plans/archive/959-ace-m2-denominator.md) 分母（`m2-denominator.md` §6–§9）里归 984 的每一行逐条核来源——30 个 OS App 身份（29 活跃 + 1 退役）、OS-064 的 35 条交付提交、6 个非 OS 批次与 3 个非 manifest 消费者（`book` 闭、`auto-gen` 由 1240 闭、`ash-gui` 余量交 986）。对账脚本 `audit_closure.py --check --controls`（三名执行者各自重跑一致）：`STRUCTURAL_INTEGRITY: PASS`、`CLOSURE_GATE: PASS (0 open blockers)`、`NEGATIVE_CONTROLS: 7/7`（删一个 App、删桌面根收据、错来源提交、旧 dispatch 计数、删消费者、篡改车道汇总、无主旧引擎可达——各须转红）。UK 13 行无 `open`。

**桌面 `shell/*.at` 三车道**（候选 = PLAN-1249 落主后的 `auto-ui-tool.exe`，auto-lang `a01d7ae5fe` + auto-ui `deb0d921`；判据为隔离复制后 4s 存活，同 OS-064 `test_v_shell_age.py`；五轮结果一致）：

| 车道 | 结果 | 处置 |
|---|---|---|
| AV（`AUTO_UI_ENGINE=ace`） | 5/5 存活 | 已闭 |
| A2R（`a2r`） | 5/5 存活（修前 1/5） | 已闭，`D-984-08` 关闭：[PLAN-1249](../../plans/archive/1249-ace-a2r-desktop-module-lane.md) 在记录/文本 A2R 车道补上单位效果语句（`storage.set(...)`）的准入与降级、文本查找一族的降级分支与按需运行时助手；auto-ui 侧缓存名去非法字符 `::`（`170171fa`）并并入包图摘要（`deb0d921`） |
| AC（`ac`） | 0/5（启动即退出） | **未闭合**，`D-984-09` OPEN，交 `PLAN-986`（r17 `V-RELEASE-WAVES` T-01/T-03/T-04 已接收）。须走 OS-064 的模块构建流程并冻结与候选同源的 `ac_text_runtime.lib`；只设环境变量补不上（984 r19 实测） |

`shell.at` 在重复拉起下约 1/10 启动期静默退出（退出码 `0xFFFFFFFF`），AV/A2R、新旧工具皆有，属既有问题，记 `D-984-11`（owner：auto-ui `ace_node_desktop` / auto-os shell）；以 4s 存活为判据的单次门对它有偶发失败的可能。

**App 多车道口径**：28 个 `launch: "ace"` 的 App **按各自声明模式**验收（OS-064 逐 App `ace_acceptance.py` 执行收据），不要求逐个三端探测——PLAN-984 §10 用户裁定 (c)，2026-12-05。

**配置文档消费者登记（CFG-HANDOFF）**：984 交付的五个产品（`auto-shell`、`auto-ai`、`auto-coder`、`auto-code-rs`、`auto-edit`）与 auto-os（含全部子模块）的已跟踪文件均**不消费** ACE 配置文档（982 `IF-982-CONFIG-ACE`：`eval_request`/`AceConfigRequest`/`ConfigDocument` 等），也不调用旧 `eval_config_with_vm`（`git grep` 0 命中；正控：auto-lang 自身 56 个文件；两名复审者独立复现）。唯一真实配置入口是 auto-ai 的 `aaid --config` / `~/.config/autoos/ai-daemon.at`，由其自带的文本解析器读取，不经 Auto 求值。配置引擎的产品消费者是 auto-man（982 的 B-CONFIG），不在 984 批次内。按 V-CFG-HANDOFF「实际未用配置的域不增加虚假依赖」，登记即闭合。本节是交给 985/B 的事实；**985 已于 2026-12-06 r53 接收**（[PLAN-985](../../plans/985-ace-m2-certification.md) §0 r53）：配置消费者登记按 V-CFG-HANDOFF「实际未用配置的域不增加虚假依赖」登记闭合，`F-14` 的 `config` 腿随之落位。

**交接（不计 984 阻塞，以 owner 计划的接收记录为准）**

| 债务/行 | 内容 | owner | 接收 |
|---|---|---|---|
| `D-984-09` | 桌面五模块 AC 车道 | PLAN-986 T-01/T-03/T-04 | 已接收（986 r17） |
| `D-984-03` | `ash-gui`/`ash-server` 装后 GUI 冒烟 | PLAN-986 | 已接收（986 r17 补记） |
| UK-11 / UK-12 | OS064/HOST 安装图；983 打包 | PLAN-986 | 已接收（986 r17 补记） |
| Node 根 AV+A2R | 1249 之后候选上的端到端重跑（现只有归档收据的祖先核验） | PLAN-986 T-01/T-03 | 已记入接收行 |
| `D-984-10` | `auto-musk` 的 `MUSK_BACKEND=vm` 可选旧车道；`auto-term` 对退役 crate 的路径钉 | PLAN-987 | **未接收**（987 文件无记录） |
| UK-06 | 981/SOURCE 冻结 SDK 钉的退役 | PLAN-987 | **未接收** |

**保留的验证边界**：PLAN-1249 的 `ace-workspace` 整组没有一次完整结果（固定门 30 分钟截止：3129 通过 / 51 失败 / 2422 未执行；补跑未留下结果），以 a2x 五包 397/397 与 `ace-adapters` 122/122 为其归档门——按未完整验证记账。984 各批次的「零新增编译警告」只有复审记录、T-05 未独立复验（复审者不能编译）。

### OS-064 归档收据（`PLAN-064` r32 `103/103` 已归档；`auto-os main` 现为 `313d336`）

本节的提交与哈希来自两个时期，逐一标明：**归档时** `main@110e834`（closeout 提交）与**当前** `main@313d336`（其后两条提交 `66661fd`「关闭 `V-SHELL-AGE` 三车道、画廊容器与桌面 Vue 车道缺口」、`313d336`「解锁 AC shell 车道、候选迁至 `.auto`、登记上游债务」）。


- **来源**：`auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md`（`status: archived`、r32、`103/103`；归档提交 `b6f303a`，`6f5782d` 为 `B-HOST` + `B-PROOF` + `V-MIX` + `SD-01`，均 `main@110e834` 祖先）；正式报告 `auto-os/docs/reports/plan-064-ace-migration-closeout.md`；规范 `SD-01` `auto-os/docs/specs/shell/ace-desktop-and-app-compatibility.md`（SHA-256 前 16，随时期而变：`66661fd` 时 `84d9a5fbbbe218d7`、`110e834` 时 `89664d20f05e3dcb`、当前 `main@313d336` 为 `2bde89aad91aa2fa`）、`SD-02` `15dd84148e9ee0e1`、`SD-03` `c954312d398d38c2`（后两者为 closeout 时的值，未按当前 `main` 复核）。`apps.manifest` 的 SHA-256 前 16 为 `9c4e0f8eb7805bc6`，三个时期未变。
- **交付面（按归档正文与 closeout，不外推）**：`B-HOST` / `B-PROOF` / `V-MIX`（`ace_host.rs` 的 `--ace-launch` / `--ace-stamp-candidate` / `--ace-engine <ace|a2r|ac>`，`vm` / `legacy` 与篡改 manifest fail-closed）；`A01`–`A30` 逐批 I/V/R 全闭（按各自声明模式验收，不逐 App 探测 AC/A2R 多车道——`984` §10 用户裁定 (c)），`apps.manifest` 29 活跃（28 `launch: "ace"` + 1 `launch: "native"` `auto-scape`）+ `auto-kanban` 退役由 `013-todo` 承接，合计仍是 A01–A30 的 30 个身份；`V-SHELL-AGE`、画廊容器与桌面 Vue 车道。
- **独立复审**：`B-HOST & B-PROOF`（`d9a104a9`）PASS；`B-ASSEMBLY-R & T-05`（`7c2e13e7`）PASS（0 P0/P1/P2）。
- **归档后在 `main` 上的门**（同一测试在不同时期的数字分别标明）：`check-app-submodules.ps1` `healthy`（`manifest_repo_entries=28 missing_pac_at=0`）；`test_v_shell_age.py --strict-shell` 归档时 `18/18`；PLAN-984 r16 在 `main@110e834` + 4 文件保留候选上独立复放 `8/8`；`66661fd` 起 closeout 报告记为三车道 `21/21`（984 未复放该数字）；`test_galleries_ace.py` 4/4；`test_vue_desktop_track.py` 3/3；`test_v_neg_and_ba01.py` 5/5；`test_host_proof_mix.py` 4/4；`cargo test -p os-desktop --offline` 36/36 + 5/5。
- **OS-064 自己的三车道覆盖范围（`66661fd` 时期，1249 之前的候选）**：`shell` / `switcher` / `notification_center` / `dashboard` 四模块在 `ace` / `ac` / `a2r` 三车道均验过；`desktop.at` **只在 `ace` 车道**验过。因此 `desktop.at` 的 A2R 是 1249 才补上的，它的 AC 车道在任何候选上都尚未验证。
- **985 侧接收（本节只落有直接归档收据的行）**：`S-20`（media/image 域，`B-A20` / `B-A21` / `B-A22`）、`S-21`（terminal 域，`B-A04 auto-term`）、`F-02`（OS Apps 载体，A01–A30 产品矩阵）、`F-03`（jade-garden，`B-A03`）、`F-04`（auto-musk，`B-A02`；`MUSK_BACKEND=vm` opt-in 车道归 `987`，`D-984-10`）由 `pending` 转 `landed`。
- **随收据保留的具名边界（不阻断上述接收）**：`shell/*.at` 在 1249 之后候选上的 AC 车道（`D-984-09` → `PLAN-986`，986 r17 已接收）；`auto-term` 的 `a2r-std` / `auto-lang` 路径钉与 `auto-musk` 的 `MUSK_BACKEND=vm` 可选车道归 `987`（`D-984-10`，987 侧接收记录待补）；`ui-gallery` 仍是 Vue 生产构建（`render: "vue"`）。原 `desktop.at` 的 A2R 车道边界（`D-984-08`）已由 PLAN-1249 关闭。
- **984 归档后的 985 侧接收（2026-12-06 r53）**：`F-14`（20 个 `auto-*` 应用仓 + config）由 `pending` 转 `landed`——仓的部分取 OS-064 的子模块健康检查与 A01–A30 产品矩阵，`config` 部分取上节配置消费者登记（984 T-05 独立复审确认 F-15 零引用账齐）。**仍留 `pending` 的 OS 行**：`F-01` 只剩 AC 半边（A2R 半边已闭；`D-984-09` → `986` FINAL，985 候选收据列为下游待证）；`K-03`、`K-05`、`K-07` 的 OS 部分无直接收据，待 `986` / `987` 收口。
- **保留件**：`D:/autostack/plan-artifacts/plan-064/` 下 4 文件（`ace-candidate.json`、`auto-ui-tool.exe`、`ui-desktop.exe`、`auto.exe`）具名持有，owner `PLAN-064 → PLAN-984 & PLAN-985`，直至 M2-B 发行打包取代该 debug 候选路径。
