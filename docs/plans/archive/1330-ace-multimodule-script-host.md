---
plan_id: PLAN-1330
status: archived
feature_name: ace-multimodule-script-host
author: []
created_at: 2026-12-10
updated_at: 2026-12-11
plan_revision: 2
supersedes_spec_components: [docs/specs/ace-migration/m2-tools.md, docs/specs/ace-migration/m2-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, stdlib]
current_step: 6
total_steps: 6
---

# [PLAN-1330] ACE 多模块脚本入口、环境变量和控制台

## 0. 变更摘要

承接 AutoPub PLAN-006 报告 A1、A3、A4。AutoLang 交付多模块执行宿主与标准库装配，AutoMan 交付 `auto <file>` 消费接线。A5 在入口接通后用真实模板定量核对，语言语义提案另行裁定。A2、A6 由 [PLAN-1331](1331-ace-tag-copy-identifiers.md) 负责。

## 1. 目标

Windows 下，AutoPub 能通过真实 ACE CLI 入口执行由入口及其导入闭包组成的出版任务，读取调用进程提供的环境变量，获得完整 JSON stdout、独立 stderr 和可判定的进程状态。入口宿主与 CLI 分别提供回归证据。模板发布仍由 AutoPub/AutoDown 消费方验收。

## 2. 架构方案

沿用项目编译、包绑定、AV 链接和每次运行的执行预算。给生产脚本调用提供显式 I/O 配置，复用现有按能力装配、AV 控制台和平台执行入口。先冻结 AutoLang/AutoMan 接口与无 I/O 项目调用的兼容合同，再接 AutoMan 文件入口。宿主项目 API 及 CLI 行为分别验证。

## 3. 技术栈

Rust、ACE Auto 普通包编译与 AV、ACE 原生标准库、AutoMan 命令行、真实 Windows 子进程。

## 4. 需求分析与背景调查

- [全局总览](../../specs/overview.md)、[ACE 项目与工具规范](../../specs/ace-migration/m2-tools.md)、[宿主规范](../../specs/ace-migration/m2-host.md)、[标准库装配](../../specs/stdlib/design/ace-binding-and-assembly.md)。外部源证据为 [AutoPub PLAN-006 报告](D:/autostack/plan-artifacts/plan-006/ACE引擎语法问题报告.md) §2、§4–6、§8–11。
- AutoMan 主线 `crates/auto/src/ace_candidate.rs` 的 `run_script_on_ace` 与 `run_sys_script_lane` 分别提交单源。探针 `e5e5f4d` 以顶格文本匹配分流、扫描同级文件，能够跑通基本多模块，仍需解决无关文件、路径、能力传递和 CLI 用户可见行为。现有 `crates/auto-man-runtime/src/rust_engine.rs::discover_project_modules` 提供根边界与模块身份规则，现行实现在根内收全量文件。
- `crates/auto-host-runtime/src/ace_entry.rs::AceProjectRequest` 携带模块、入口、测试和编译能力；`crates/auto-lang-ace-host/src/project.rs::compile_project` 只消费请求模块。`crates/source-query/src/modules/packages.rs` 已有 `assemble_auto_package_stdlib_inputs`、`assemble_stdlib_for_cap_profile`，包括 `std.env` 所属 sys 装配。普通 Auto 与 aggregates 入口形和导入规则需先用真包链验证，能力选择须区分编译依赖与运行授权。
- `project.rs::run_entry` 走无 provider 的 `execute_generation`。`crates/av/src/modules/packages.rs::PackageAvTarget::run_platform_value_with` 和 `auto-lang-ace-host/src/lib.rs` 的 sys 路径已有执行预算、console capture 及平台 backend 的接点。接入时保留 stdout、stderr、返回值、错误和取消各自的观察通道。
- 初查用 AutoPub 现有 Windows 探针二进制（未启用脚本方言）新建临时双模块，`return probe()` 退出 0，`env` 为 `source.module-missing`，`print` 到执行期为 `host.unauthorized: no provider`，普通记录元素传值为 `source.view-escape`。这组结果没有使用主线重编译，也没有走完出版模板。
- 用户已批准开工及 AutoMan 消费接线。A5 按原只读规则运行真实出版模板，是否放宽另行裁定。AutoMan 消费接线依其仓库规则实施。

## 5. 详细设计

1. **模块闭包。** 生产脚本用受检导入及模块身份发现依赖。使根目录只影响可发现范围，绑定以入口可达闭包为准。覆盖冒号导入及实现支持的模块路径，校验规范化根、重名、缺失和显式引用非法模块。目录里的独立探针、非法文件名和未引用的错误源码可与脚本共存。使用同一规则跨 console/sys 两车道分流，向 CLI 保留原入口形、输入、配置诊断、退出和引擎身份语义。
2. **环境变量。** 优先复用已交付的 `std.env` 源及按需装配。为旧脚本的 `use env: get` 接既有 Auto 模块导入规则支持的标准库短名，用户明确提供的同名模块按既有优先级解析。实现范围覆盖项目入口 `env.get` 和已定义的缺失键空文本语义。Windows 上验证中文及空值。宿主显式提供或许可读环境的能力，CLI 按其现有进程环境契约接入。核对 `platform.env` 同时包含 get/set/remove 的事实，并用真正的运行边界确保读权限无法写入或移除进程环境，同时核对额外平台授信。无授权请求仍由编译、链接或宿主给出可验证的拒绝。
3. **输出。** 复用现有控制台 provider、预算和捕获结构。宿主返回分别捕获的 stdout/stderr，CLI 将脚本 stdout 直接交给消费者，ACE 诊断及 CLI 信息走其专属输出路径，JSON 用调用方收到的原始 stdout 校验。保持入口剩余墙钟、取消和 scratch 释放。
4. **A5 回跑。** PLAN-864 的拥有型迭代视图仍是只读投影。已复现 `id(xs[0].clone())`、`len_of(row.token.clone())`、克隆记录绑定到局部后 `len_of(local.token)` 在 AutoPub 探针可通过，直接 `len_of(row.token)` 在 verifier 拒绝。记录和文本快照按类型使用，`str` 返回不能直接返回变为 `Str` 的克隆，数字字段直接读。对真实模板用开关成对定位，记录实际受阻位置、接收/返回类型、现有可用改法及 stdout oracle。PLAN-1182 自动克隆检测整项文本视图，无法覆盖记录或字段投影，其能力键还会开启其他脚本语义，保留为实验对照。若真实模板仍显示成规模阻塞，另提优先只读文本形参投影、其次脚本专用可克隆记录快照的分项方案，核查别名、生命周期、复制成本、普通 Auto 负控和容器原值。循环中直接修改拥有型元素、全局放宽 view-escape、改变 `.clone()` 返回类型均无本计划契约。AutoDown 模板的 `pub`、导入顺序和独立 `probe.at` 由来源方按现有规则处理。

   临时副本实证（普通 Auto、沿用报告的 `env` 占位模块）：`academic.at:63` 改成 `to_pub(b.clone())` 后，首次诊断推进到 `ir.at:439` 的 `index_or` 从 `[]str` 返回 `xs[i]`。单独重放 `index_or`，返回 `Str` 且分别克隆列表取值与 `fallback` 的版本执行成功，保留 `str` 签名的直接 `.clone()` 版本在 verifier 拒绝。把 `Str` 版本应用到模板副本后，首次诊断推进到 `ir.at:510` 的 `authors.push(value)`，错误为 `source.move-required`。后续移交应核对拥有值转移与原值后续使用，模板全程结果未验。

### 规范增量

- **SD-01** [m2-tools.md](../../specs/ace-migration/m2-tools.md) 项目入口从纯运行结果扩为可显式配置的脚本控制台与按执行授权装配的系统模块，记录兼容的纯项目/测试/检查调用。对应 AC-01、AC-02、AC-04。
- **SD-02** [m2-host.md](../../specs/ace-migration/m2-host.md) 记录项目脚本环境读取、console 捕获、取消与授权边界。对应 AC-02、AC-04。
- **SD-03** AutoMan `README.md` 与 `README.cn.md` 的使用章节。记录入口闭包与两条 CLI 车道的行为。对应 AC-03、AC-05。

## 6. 测试设计

| 用例 | 真实入口与判定 |
| --- | --- |
| V-01 | 项目 API，经真实标准库和 AV，入口导入同级 helper 与 env。子进程提供有值、中文、空值及缺失键。按捕获字节核对 stdout JSON，stderr 核对独立标记，报告值单独核对。 |
| V-02 | 同一宿主路径，空授权的 print/env 明确拒绝。只读授权下尝试 set/remove，验证拒绝及标记值。测试取消、墙钟、预算、scratch 回收，复验纯项目、检测与独立测试。 |
| V-03 | 真实 `auto <file>` 两条 ACE 车道。多级可达导入；不相关 `probe.at`、连字符文件和坏源不进入闭包；导入缺失、身份冲突或越界给出原模块与定位。另检查单文件、stdin、argv、配置错误与预算现有基线。 |
| V-04 | 真实 AutoPub 出版调用或等价真实模板入口，验证子进程 stdout 整体可解析并对照 JSON 字段、stderr 和退出状态。视图核对单列方言开关、已有稳定写法及下一阻塞。 |

定向测试从 `p971_project_proof`、`p971_tool_face`、`p982_sys_text_entry`、`p982_script_stdin_console` 与新增具名用例开始。最终固定组并集拟为 `cargo t auto-host-runtime ace-facade ace-host ace-console ace-source`，修改共享 stdlib 装配时加 `ace-stdlib`，修改 AV 平台执行时加 `ace-av`。CLI 在 AutoMan worktree 执行命令入口集成。Windows/Linux 按仓库裁定执行各自腿，Linux/WSL 结果不计入 Windows PASS。新增验收均未执行。

## 7. 验收标准

- **AC-01** 项目入口按需取得真实 env 标准库依赖，支持用户模块、标准短名及既有全名进入正确声明，缺失和重名可定位。V-01/V-03。
- **AC-02** 宿主输出、返回和诊断独立，读环境授权无需写权限，未授权及超限均有区分度。V-01/V-02。
- **AC-03** AutoMan 两条脚本车道正式接入口导入闭包，入口之外的独立脚本不影响执行。V-03。
- **AC-04** 保留无 I/O 请求、单文件、测试检查、墙钟、取消和当前平台边界。V-02/V-03。
- **AC-05** 交付实际 CLI 的 JSON stdout 与 `AutoPub PLAN-006` 回跑记录。真实模板如有后续语法或语义阻塞，逐例记录并归属。本项的宿主正例不能代替出版模板通过。V-04。
- **AC-06** 独立复审核对 AC、拒绝正负控、健康与规范增量，提交后完成固定组门和产品 CLI 验收。

## 8. 执行步骤

- [x] T-01 work，冻结包编译、std 闭包装配、入口 I/O 和 AutoMan 接口，使用 `packages.rs`、`ace_entry.rs`、`project.rs` 确认当前支持与缺口。AC-01 至 AC-04。
- [x] T-02 work，按需装配 `stdlib/ace/sys/env.at` 与平台依赖，完成读权限及 resolve/execute 正负控。依赖 T-01，AC-01/02。
- [x] T-03 work，项目宿主接 console/provider、诊断与执行预算，从现有 API 运行 V-01/V-02。依赖 T-01，AC-02/04。
- [x] T-04 work，AutoMan 在同组兄弟 worktree 对接，运行 V-03/V-04，输出 A5 的逐例结果。依赖 T-02/T-03，AC-03/05。
- [x] T-05 review，独立审查验收与跨仓接口、规范增量、各处故障回退及源码健康。依赖 T-04，AC-06。
- [x] T-06 merge，按用户裁定合入、回填规范并完成归档清理，记录到期批量回归未执行。依赖 T-05，AC-06。

AutoLang worktree `C:/Users/zhaop/.codex/worktrees/lang-1330/auto-lang`，AutoMan 同组兄弟目录，将测试材料登记于 `D:/autostack/plan-artifacts/plan-1330/`。分支依各仓约定。工作树与材料目录已创建并登记，下面记录实际验证。

## 9. 复审记录

`stage: work | PLAN-1330 | r2 | outcome: in progress | next: combined template replay and review`。AutoLang `fc1feb0850`；组合入口 `259934fc16`（含 PLAN-1331 `f0e49e3331`）；AutoMan `810dc77`；AutoDown `6cdc263`、AutoUI `4a6de667`、AutoWeb `60ff12f` 为同组只读依赖。宿主将运行入口和初始化器的静态调用/闭包目标保留至链接，自实际链接产物再次核对授权，避免把 `sysplat_win` 中与 env 读取无关的文件操作误纳授权。权限拒绝正控与 env set/remove 零副作用已实测。

| 定向范围 | 执行与结果 | 构建 | 发现／运行／清理 |
| --- | --- | --- | --- |
| AutoLang `p971_project_proof` 的 `p1330_` | 首跑 2 个失败，短名重导的冒号拼法和 std 平台文件导入参与授权分别修复；复跑 2 通过，1 未选 | 首跑 137 s；复跑 24.17 s | 复跑 1.717 s；新增例 0.614 s、1.710 s |
| `ace-av --lib` 的入口闭包和普通包世代全局 | 2 通过，66 未选 | 93 s | 运行 0.223 s；发现及清理独立时间未观测 |
| AutoMan `plan1330_project_script_cli` 三例，加 PLAN-982 单文件双输入正控 | 两次分别核出 stdlib 入口能力及受检文本能力接线遗漏并修正；最终 4 通过，3 未选 | 最终 18.95 s | 运行 9.091 s；新增例 0.139/1.333/2.625 s |
| AutoDown 真实模板先行回跑，未组合 PLAN-1331 | 原文件初次诊断落在 `ir` 语法；副本补公开性及导入顺序并临时绕开 2 个旧保留词后，真实 CLI 到 `academic.at` 的 `source.view-escape`，退 1，stdout 0 bytes；无 env 占位件 | 复用刚构建 AutoMan | 两次子进程墙钟 1.882 s、4.524 s |

组合验证使用相同真实源、真实环境变量及同级独立 `probe.at`，临时副本只补公开性与导入顺序。AutoPub 的方言探针也已完成，SHA-256 `271e7afbb680b5e29bb969018b6dfd9db1cae1819c89b75c662d6d85f093c9b2`。在同一报告副本的 A/B 对照中，`shell.script-dialect/1` 关闭（1.716 s）与开启（1.735 s）均退出 1，第一处为同一个 `academic.at:63` 的记录视图。此次方言对照沿用 AutoPub 报告的 env 占位，生产入口复跑使用真实 env。

`stage: work | PLAN-1330 | r2 | outcome: in progress`。用户批准实施，A5 继续采用只读视图规则，入口接通后真实出版模板回跑，语义扩展另行裁定。 工作树采用 Codex 分组路径，AutoLang 基面 `380cab507b`。

`stage: new | PLAN-1330 | r1 | outcome: pass | next: user（确认实施范围）→ work（T-01）`。已有探针结果见 §4、§5。这里的 pass 只表示计划起草完成。


`stage: review | r2 | review_scope: final | outcome: pass | next: merge（固定组与合入）`。冻结实现 `259934fc16` (AutoLang combined), `810dc77` (AutoMan)。组合 CLI 3/3，构建 43.15 s，执行 2.985 s。真实原模板退出 1（3.633 s），停止于 office_book 导入顺序。只补公开性与顺序后的真实模板退出 1（5.472 s），首处 academic.at:63 的只读元素传值。stdout 均为 0 字节。A5 按裁定保留。 [复审记录](../../reviews/1330-ace-multimodule-script-host-review.md)。


`stage: merge | r2 | outcome: gate queued`。共同候选本轮已准备到 `c8b4eb447f`，按仓库规则等待同机其他构建和测试离开后运行 8 个固定组、7 个调用的 Windows 合入门。已验证的候选与复审的 `crates/`、`grammars/` 树逐字节一致。队列日志 `D:/autostack/plan-artifacts/plan-1330/merge-gate-queue.log`。合入、归档和清理尚待门禁结果。

`stage: merge | r2 | outcome: blocked`。2026-12-11 在 `9f6d6f2c5f`（基面 `675c581a8b`）完成首轮 Windows 固定组合门 `cargo t ace-syntax ace-source ace-facade auto-host-runtime ace-host ace-console ace-av ace-stdlib`。显式准备 1096.893 s，运行命令整段 2052.323 s，清理时间未单列。回执 `D:/autostack/plan-artifacts/plan-1330/merge-results/results.json`，SHA-256 `77562588f55a43f5c86b8ecdc600380ce75d7202f2efb85d4260c5b15445420c`，`gate_passed=false`。

| 调用 | 通过 | 失败 | 无终态 | 条件排除 | 发现 s | 执行 s | 退出码 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `ace-syntax` | 175 | 0 | 0 | 0 | 2.369 | 5.883 | 0 |
| `ace-source` | 1359 | 3 | 0 | 1 | 2.524 | 20.708 | 100 |
| `ace-facade` | 233 | 0 | 0 | 5 | 35.796 | 98.555 | 0 |
| `auto-host-runtime` | 143 | 0 | 0 | 0 | 1.558 | 3.280 | 0 |
| `ace-host ace-console` | 86 | 59 | 0 | 0 | 1.251 | 63.276 | 100 |
| `ace-av` | 2049 | 52 | 382 | 1 | 8.199 | 1800.084 | 124 |
| `ace-stdlib` | 2 | 0 | 0 | 0 | 2.061 | 6.006 | 0 |

- `ace-source` 的 `p116_bool_properties_emit_the_boolean_branch_shape`、`plan1216_w4g_age_package_helper_to_int_returns_i32`、`p981_scenario_entry_accepts_hook_handlers` 与 PLAN-175 / PLAN-1327 的基线首诊断相同，PLAN-177 在另一个工作树复现相同三项失败，归 AGE 源码组处理。 [PLAN-1327 复审](../../reviews/1327-a2r-codegen-record-pack-and-av-backend-builtins-review.md)
- `ace-host ace-console` 多个失败命中宿主测试的过时路径。基面与当前主线的 `tests/conformance/build.rs` 同为 blob `1494b957aa6011f4fdc93a552919fe8518b4dcbc`，用 `.ancestors().nth(4)` 求仓根。迁移后该表达式在专用工作树取到工作树组外目录，并拼接已迁移的 `crates/auto-lang-core` 与固定 `target/debug` 工具路径。由宿主测试基础设施处理。另有 `av_source_inventory_denominators_replayable` 的清单身份断言失败。
- `ace-av` 到达 1800 s 进程截止，382 项无终态。52 个失败中，一个是 PLAN-1331 漏迁 `tag` 夹具，已修复并复验。PLAN-177 独立 AV 回执中，46 个同名用例也失败，此次门禁因预算失败的另外 5 个用例在 PLAN-177 通过。PLAN-177 的 AV 进程同样到达截止，2069 通过、47 失败、374 无终态。其回执 SHA-256 为 `23afe37338c6e2c41252c0ec1bba25c40476f48ed26e7daedc606bc580194d9f`。两次 AV 门禁分别保留实测结果。 [PLAN-1331](1331-ace-tag-copy-identifiers.md)
- 用户确认继续执行常规门禁，范围外问题单独处理。两仓的待交付提交及验证材料保留。固定组合门在更新后的冻结候选取得完整通过后，继续合入、归档和清理。

共同候选已更新至 `78c9e929b6`（基面 `5eaec5cd1e`），归入六处测试夹具修复 `18c3e5776a` 的等价提交。`git range-diff` 核对原五个补丁等价，规范增量沿用复审版本。AutoMan 仍为 `810dc77`，依赖检出保持原冻结身份。待 AGE 源码组、宿主测试路径和 AV 门禁取得可用基线后，以当期基面重跑固定组合。消费者范围补入 `ace-native` 和 `ace-a2x`。

更新候选后的 AutoMan `cargo nextest run --locked --offline -j 2 -p auto --features ace-candidate --test plan1330_project_script_cli --no-fail-fast` 通过 3/3，未选 0。构建 276 s，执行 3.467 s，命令全段 304.718 s。跨模块 JSON 与独立 stderr 2.552 s，sys 的 stdin/argv 1.466 s，缺模块诊断归位 0.909 s。清理及发现未单独计时，无新增用例。

用同一二进制（SHA-256 `9b1d7e6a24cb389244e9d2a92c2f23620c9de366a3f9fc78d3c7d7d384a87028`）和 AutoDown `6cdc263` 的 `host/publish.mjs --source samples/research.ad --template academic --auto-engine ace --skip-pdf` 再跑实际宿主。原模板退出 1（2.449 s），首诊断为 `office_book` 的导入顺序。仅调整公开性和导入顺序的副本退出 1（3.957 s），首诊断仍是 `academic.at:63` 的 `source.view-escape`，两次 stdout 均 0 字节。宿主从样本生成输入并经真实环境变量传入。日志 `D:/autostack/plan-artifacts/plan-1330/merge-rebased-*.log`。

2026-12-11 冻结合入裁定。用户确认只修本次引入的失败并直接合并。唯一确认项为旧 `tag` 夹具，已迁到 `enum` 并定向复验。本次接受已记录的固定门失败、无终态和待复跑范围，固定门原结果保持 `gate_passed=false`。AutoLang 从 `7c679d2051` 快进至补丁等价的候选 `fcd29324f1`。AutoMan 主线交付 `810dc7740`，项目宿主提交 `9e4b2f617e`。本次直接合入未执行到期批量回归。 [交付记录](../../reports/1330-1331-autopub-ace-delivery.md)

`lang-1330` 的五个工作树均经 `wt-guard.ps1` 核验后移除，AutoLang 与 AutoMan 交付分支已退役。临时材料已折叠至本节。首轮清理因执行策略受阻，用户随后明确授权删除。重新核验路径、归属和 reparse point 后，PowerShell `Remove-Item -LiteralPath ... -Recurse` 退出 0，确认 `D:/autostack/plan-artifacts/plan-1330` 已移除。清理前登记 49,238 个文件、21,175,498,084 逻辑字节。T-06 已完成。

## 10. 待澄清事项

- 已分别验证普通生产入口和 AutoPub 方言探针。A5 仍按批准的只读规则执行。真实模板在 `academic.at:63` 受阻，是否扩大语义留待后续语言裁定。
