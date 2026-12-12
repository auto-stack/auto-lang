---
plan_id: PLAN-1335
status: archived
completion_kind: delivered
feature_name: 生成 HTTP 服务装配受检 Rust provider
author: [Codex]
created_at: 2026-12-11
updated_at: 2026-12-11
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-web, auto-a2r, auto-abi]
depends_on: [PLAN-890, PLAN-1247]
current_step: 5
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
- [Design50](../../design/50-autoweb-service-framework-and-repo-boundaries.md) 及 [PLAN-890](890-auto-web-independent-repository-delivery.md) 定义依赖、真实消费和分发边界。Reader-012 的失败/对照是前置需求证据。PDF 产品提取器由 Reader 后续单独消费。
- 复现基线 AutoWeb 2db8094893d6cba4cddd8be0d08c0d68bfed9e9a，已经含作用域修复。AutoLang ffd00fa936 配套发射。AutoDown 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207 作为固定兄弟依赖。实施采用上述配对基线以重放原始失败。
- 案例报告中的未定义函数出自发射器。普通 A2R worker 的包分支未带已准入 provider；PLAN-1247 提供显式包绑定入口。读取 ABI/构建能力，不以拉起 worker 或改 Reader 源绕过 Web 发射。

## 5. 详细设计

- 首验 Windows MSVC 与单个项目级受检 Rust provider。模块 AST 决定导入，作用域中的签名来自准入事实。缺失、声明身份、目标、ABI 签名或冲突在生成阶段具名失败。无 provider 的原有路径保留。
- API/伴生模块的验证和写出使用同一份发射输入与结果，provider 源与契约及链接输入可校验。provider 的准入和装配新鲜度探测保持只读，现有 Cargo.lock 首次绑定保持。生成成员携带可重定位链接和运行资源，冷启动在清理环境中以真实请求验证。
- 受检桥范围以原样 fixture 所需的同步借用 UTF-8 输入及整数返回为最低门槛。保守拒绝当前 Web 发射未覆盖的 ABI 形状。Reader 产品提取器的第三方依赖与实际数据形状留待后续消费验证。

### 规范增量

- SD-01 目标 AutoWeb 的 docs/specs/http-contracts.md。现有受检 HTTP 发射不装配项目级 Rust provider。交付后声明语法、模块作用域、晋级诊断和发射边界依 AC-01/02。
- SD-02 目标 AutoWeb 的 docs/specs/generated-service-member-delivery.md。生成收据和可重定位服务增添受检 provider 构建与运行输入，依 AC-03。正式发布规格由后续合入确认。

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
- AC-04（review） 独立复核冻结双仓源码、发布输入、工作阶段证据和规范增量。已通过。
- AC-05（merge） 冻结合入组合、归档和受检清理。已完成。

## 8. 执行步骤

工作树组 C:/Users/zhaop/.codex/worktrees/lang-1335，兄弟 auto-web、auto-lang、auto-down。修改仓使用 codex/plan-1335-dev，auto-down 固定 detached。材料 D:/autostack/plan-artifacts/plan-1335。

- [x] T-01（work）配对基线及工作树，确认正式 Web 入口和可复用语言发射接缝。
- [x] T-02（work）实现受检符号、ABI 发射、生成成员链接和分发，覆盖 AC-01/02/03。
- [x] T-03（work）执行 V-01～05，提交两仓 work 产出和 Markdown 核验摘要，暂停。
- [x] T-04（review）独立复审，覆盖 AC-04。
- [x] T-05（merge）最终门、归档及清理，覆盖 AC-05。

## 9. 复审记录

2026-12-11 · stage: new · PLAN-1335 r1 · outcome: pass · next: work。基线及授权见 §4。

### 2026-12-11 · stage work · PLAN-1335 r1 · outcome pass

T-01～03 和 AC-01～03 工作阶段验收完成。按用户授权在 work 后暂停。后续为独立 review。T-04/05 保持待授权，保留三树、双分支及本地材料。目标为 Windows x64 MSVC，工具链 rustc 1.98.0（88d9e12ae）。

| 仓 | 代码提交 | 配对基线 |
| --- | --- | --- |
| AutoWeb | a5ebc384547182c5a07b5d5868a79659d7fee6fd | 2db8094893d6cba4cddd8be0d08c0d68bfed9e9a |
| AutoLang | 6266ca73d56ab81c074f4c5549d59b05bc63f8bd | ffd00fa9362c94213f71d12d2944109532e160cb |
| AutoDown | 6cdc26304a4c5273a33fe8ab7b13cd5729fd8207 | 同提交、只读依赖 |

AutoLang 复用 Rust 注解导入、通用准入、shim 与 A2R ABI wrapper，在已声明模块内提供同步借用文本的纯 i32/bool 调用。AutoWeb 让已核的伴生模块发射结果进入正式成员，在生成收据记录 provider、shim、ABI 合同、目标及生成构建输入。Cargo.lock 沿用既有首次绑定和新鲜度检查。Cargo 构建钩子在目标 profile 产出并链接 MSVC import lib，把按输入身份命名的 DLL 放在服务可执行文件旁。导出包保留受检编译单元和构建输入，迁移后可由包内 Cargo 重新构建。根输入沿 PLAN-1320 已有 web-install 口径加上 stdlib assembly 在编译期嵌入的 crates/auto-macros/src/lib.rs，按内容入清单。PDF 提取器的外部 Cargo 依赖、实际 ABI 和 Reader PDF 页面定位仍归 Reader 后续消费。显式其他引擎对本 provider 路径具名拒绝。

原样夹具四个输入逐字节与 Reader 证据一致。正式公开入口为 auto_web::generate_api、backend_generation_is_fresh、delivery::export_rust_service 和 verify_delivery_bundle。小型命令适配器 probe.exe SHA-256 6c4e6e500fcffe8b99719c69b6b14c979c30dc78ae49cbe822ea3d70b26fb9d4，用于 7b205c6 生成、原地构建、正反对照。最终迁移验证使用 a5ebc384547182c5a07b5d5868a79659d7fee6fd 构建的 probe-reloc.exe，SHA-256 139c0fc203c57a17be2912358d274041c678020839af46224ce578dd2dff708b。两次 Web 源之间的唯一差异是导出根输入列表。原地和迁移包从 Cargo 真实链接，冷启动用独立 TCP 客户端和清理过的运行环境调用 GET /api/probe?text=book。下表的构建是独立准备命令，HTTP 时长含进程启动、请求和回收。

| 用例 | 实测结果和耗时（秒） |
| --- | --- |
| V-01 | 原样生成 2.434，Cargo 构建 159.466，收据核验 0.220。冷启 HTTP 200 / JSON 4，0.214。 |
| V-02 | 只改 provider 实现，加 37。旧收据失效 0.152，重新生成 3.400、构建 19.794、收据核验 0.240。冷启 HTTP 200 / JSON 41，0.568。 |
| V-03 | 缺源 0.138、provider 身份不匹配 0.131、注解签名不匹配 0.231，均 exit 1 并包含 authority.at 与 f0_text，未创建工作区。另从已有可用工作区移走源，复用和生成均拒绝、旧收据 SHA 保持，恢复源后重新可用（0.817）。Linux 目标声明具名拒绝（0.171）。只在 api.at 声明导入时，authority.at 无法调用该符号（0.225）。 |
| V-04 | 正式导出 33.411，移动到独立目录后完整性验证 1.372。从空 target、无原 SDK 选择变量及无 RUSTC_WRAPPER，执行 cargo build --offline --locked，295.500。直接运行迁移包构建的 exe，HTTP 200 / JSON 4，0.662。 |
| V-05 | 原纯 Auto 对照生成 3.810、构建 14.325，冷启 HTTP 200 / JSON 4，0.682。定向既有 Web 和语言结果见下表。 |

原样 exe 和 DLL 的 SHA-256 分别为 c3e7b74bde00f60c38f40caa0a911af6c44ed3d9eeb22a0571a701ad4ed3db41 和 00f03dcae0513d32194f0f6a50d7a8d435557757eeff89ecd481512c77ae3cad。provider 编辑后的 exe 摘要为 e16bf9064828a20cae614c296e133f4187080fb51033c463baeb1de03750c610。迁移 exe、DLL 和锁文件的摘要依次为 3dea1601ffa684c698ae8bfdd6c8c4e41cb867921f18a37e90a77cdff735e970、c4c4557a424ecc784c6818ac5d103d59077bacca9c83dfd2c5e17626d3dc2c3d 和 7cf9f065f99f85ad65f887e313985de7d9433485053aa1be694f9c991a1d73c1。原始日志、输入摘要和分阶段计时在 D:/autostack/plan-artifacts/plan-1335/，其中 replay/observations.json 是原始结果，reloc/observations.json 是修复后 V-04 的实际结果。首次空 target 迁移构建 270.996 秒、exit 101，暴露导出缺少 stdlib assembly 的 compile-time 指纹输入。a5ebc38 修复后重导出并从空 target 通过。初次开发编译因 types_at 遗留变量引用失败（E0425），改用已冻结模块存在性后通过。修复后增量构建 8.81 秒，适配器链接 8.306 秒。

| 测试范围 | 实际结果 | 显式准备（秒） | 测试进程墙钟（秒，含清理） |
| --- | --- | --- | --- |
| auto-web / checked_rust_provider 两个新增用例 | 2/2，分别覆盖受检生成与源码/产物失效、三类具名拒绝与零写 | 13.651 | 3.041、0.153 |
| auto-web / 既有 scoped_api_generation_preserves_helpers_imports_and_resource_adapters 与 plan046_types_at_ | 3/3 | 21.776 | 6.091、7.683 |
| ace-a2x-rust / web_lib::tests::，候选提交 | 5 PASS、1 FAIL、6 过滤 | 135.269 | 0.219 |
| ace-a2x-rust / 同一过滤，原始基线 ffd00fa936 | 5 PASS、同一项 FAIL、6 过滤 | 12.341 | 0.094 |

定向测试准备使用 cargo test --offline -j 2 -p <package> --no-run 及上述实际 target，随后直接运行收据所指的测试二进制和过滤项。发现和测试内清理未独立计时，计入测试进程墙钟。两项新增用例均低于 10 秒。语言用例 emits_dynamic_json_try_catch_and_list_reuse_clone 在原始基线和候选均于同一断言失败，打印的 Rust 逐字节相同（规范化换行 SHA-256 0a4456debf94fe3618ef33ff3f4883a143595df06d4c32c3e8fdc0c01a6cbeec）。归为基线既有 JSON 发射失败，保留原用例和断言。基线复跑后已恢复 6266ca73d5 分支且工作树干净。

next: review，经用户授权后启动。

### 2026-12-11 · stage review · PLAN-1335 r1 · outcome needs_fix

用户授权复审、合入与清理。独立复审在冻结双仓上核出侧车桥接覆盖和共享 target 的 DLL 同名冲突，重开 T-02/T-03 的受影响门。无关 Reader 历史及在途 PLAN-1329 的前置需在主线候选隔离。详见[独立复审](../../reviews/1335-web-checked-rust-provider-review.md)。

### 2026-12-11 · stage review · PLAN-1335 r1 · outcome pass

AC-04 由独立上下文 final_review 核定。冻结候选 AutoLang a6ec7b0947、AutoWeb 8254ff1、AutoDown 6cdc263。侧车覆盖和共享 target DLL 冲突均已修复并实测关闭，当前主线配对完成 V-01～05。规范审定为 AutoWeb 自有两份规范。固定语言组、落地与受检清理归 T-05。详见[独立复审](../../reviews/1335-web-checked-rust-provider-review.md)。

### 2026-12-11 · stage merge · PLAN-1335 r1 · outcome blocked

在 AutoLang `f55e3bcefb7ddd696ad83e7590137e6252c94f39` 的独立工作树串行执行 `cargo t a2r-std auto-host-runtime auto-generation-core ace-source ace-a2x`。该提交仅因前置计划簿记变更移基，`git range-diff` 与文件树比对确认受审实现和依赖不变。五组准备通过，墙钟 906.336 秒，不含等待。执行器墙钟 164.030 秒，退出 1，原始 `gate_passed=false`。`a2r-std` 116、`auto-host-runtime` 143、`auto-generation-core` 45、`ace-a2x` 672 项执行通过。`ace-source` 1359 通过、3 失败、1 跳过，原有选择与断言保持。

三项失败分别是 `plan116_bool_property::p116_bool_properties_emit_the_boolean_branch_shape`、`plan1216_wave4g::plan1216_w4g_age_package_helper_to_int_returns_i32` 和 `plan981_g2_hooks::p981_scenario_entry_accepts_hook_handlers`。[PLAN-1334 的干净 AutoLang 主线核验](1334-ace-diagnostics-str-accum-list-view.md#复审记录)记录了同样三项失败。本次与 AutoUI PLAN-178 的 `ace-source` 原始标准输出逐项比对，归一化进程 ID 后一致。原始收据 `review/merge-gate/run/results.json` 的 SHA-256 为 `b1610945d0eee52abf6e3ec45136316e5d5be7203106abb7e5e2b17a7a8c5a4a`，比对记录 `review/ace-source-baseline-comparison.log` 的 SHA-256 为 `fb670e645e0443816ffe344b2d110b52ec01496d01f05043a8bec12ebea91087`，均保留在 Plan 本地材料目录。

用户决定等基线修复后合入。PLAN-1327 移基候选 `2a79b6a209` 的 `ace-source` 全组执行通过，三项原失败均为 `ok`。其 `ace-av` 达到 1800 秒组时限，64 项尚无终态，修复仍未进入 AutoLang 主线。恢复 T-05 时先核验主线修复及依赖，移基后复核受影响的实现和证据，再按用户要求串行运行完整五组。各组通过后合入、归档并按 guard 清理。当前 AutoLang 和 AutoWeb 的候选工作树、分支及本地证据仍在，AutoDown 未登记本 Plan 的独立工作树。

### 2026-12-11 · stage merge · PLAN-1335 r1 · checkpoint landed / canonical_verified / archived

AutoLang `4070c900402bab7526589228bd66272391b0b3a9`，基线 `13e282c444b203b04c369cf4c466699c9f2a2202` 包含 PLAN-1327 `8a567333edf4a78fe991cef8f2fbb8ea1223af16`。AutoWeb `8254ff17f5a230e19c90bb73290899f18ad277d7`，含作用域修复 `2db8094`。两仓本地 `master` 均快进。AutoLang 三个已审补丁经 `git range-diff` 确认为等价，移基树与双亲合并预演树一致。AutoDown 固定 `6cdc26304a4c5273a33fe8ab7b13cd5729fd8207`，本计划源码改动落在 AutoWeb、AutoLang。

| 固定组 | 执行通过 | 保留排除 | 测试进程墙钟（秒） |
| --- | ---: | ---: | ---: |
| `a2r-std` | 116 | 0 | 9.978 |
| `auto-host-runtime` | 143 | 0 | 4.066 |
| `auto-generation-core` | 45 | 0 | 1.037 |
| `ace-source` | 1362 | 1 | 15.029 |
| `ace-a2x` | 674 | 14 | 108.838 |

Windows x64 MSVC。`cargo t a2r-std auto-host-runtime auto-generation-core ace-source ace-a2x --prepare-only --debug-tools` 准备 542.122 秒，串行 `--run-prepared` 执行 152.326 秒，均退出 0。准备和执行前等待分别为 0.183 和 91.228 秒。执行收据 SHA-256 `34f5b8085ee793c4f9e6e9494974f2d828c822e36d03b0a3654084b1029a661e`，源码状态 `a077403066cd69e453e6d6c35f12d02d8750c20570bad240f7a0bba9912079f6`，固定组配置 `13ca423842d8d3e660dc93a21c093c6f556ea0a0476c74009fe3c429c8b87564`。三项历史 AGE 失败在 `ace-source` 中均实际通过。

AutoWeb 实际构建 0.883 秒，适配器链接 2.768 秒。Web 测试准备 7.599 秒，受检 provider 4 项、作用域对照 1 项、类型对照 2 项均通过。原样服务生成 1.621 秒、Cargo 构建 40.377 秒、冷启请求 0.690 秒，返回 HTTP 200 / JSON 4。只改 provider 函数体后，旧收据失效，重建后 HTTP 200 / JSON 41。缺源、身份和签名错配具名拒绝，纯 Auto 对照仍返回 200 / 4。导出包从空 target 以 `cargo build --offline --locked` 构建 177.966 秒、冷启请求 0.709 秒，返回 200 / 4。HTTP 收据 SHA-256 `1ec4a92ad73480be2c78820212b32525a0f4a63c09b9d83bff443f38b078975f`，导出清单 `6592a00060cdefbcc8a21a6957097538c5884f065c37c8fdf39a3c603988bc47`，适配器 `d619be60854ad4df8344fa101ced589d4a5010d27d372a7d440ea225e6044148`。首次手工链接探针缺少 Cargo 提供的 Windows 原生库搜索路径，退出 1。探针按 Cargo 构建回报补齐路径后重跑，双仓产品源码保持冻结。

原样夹具取自 Reader-012，重放顺序为生成、Cargo 构建、服务直启和 `GET /api/probe?text=book`。导出调用 `export_rust_service`，移动后用 `verify_delivery_bundle` 回读。纯 Auto 对照复用同端点。原样输入 SHA-256 如下。

- `pac.at` `3ba72bfd4305f6488f20f3c3bdcce81bffe006f29e2aebac32a6abfcf975b239`
- `src/back/api.at` `58d411b357c7d9acf48702750088d560100ce70ad2e3b124d41b27686f9d21b4`
- `src/back/authority.at` `eb5e2c235ad20b8db602918986c839c749dce0a494088d61c5d10bb7fbfc9314`
- `f0_text.rs` `e21cee0317080a401bfd97031add2791be13975e8dfc6f2ae7569979f365ce2a`

正式规范以 AutoWeb 所有的 HTTP 合同与生成服务分发文档为准，两份规范的提交字节和哈希已回读。[交付报告](../../reports/1335-web-checked-rust-provider-delivery.md)

### 2026-12-11 · stage merge · PLAN-1335 r1 · checkpoint cleaned

Windows PowerShell 逐树运行 `wt-guard.ps1`，AutoWeb、AutoLang 均返回 clean，再移除两工作树及其 `codex/plan-1335-dev` 分支。AutoDown 的本计划独立工作树已不存在，Git 无登记。三项聊天工作树附件已解除。冻结期临时引用 `refs/plan-1335/frozen-work` 和空工作树组 `C:/Users/zhaop/.codex/worktrees/lang-1335` 已移除。

材料 `D:/autostack/plan-artifacts/plan-1335` 经 guard 扫描后已删除 101,552 个文件，共 30,593,885,306 字节。两盘的专有构建输出分别随工作树组与材料目录清理。保留登记已更新为 `deleted-at-merge`。迁移包的 exe 与 DLL SHA-256 分别为 `fc28b48f9f728f4ea6e1f69e2118c3c6a4253bedf38d0b0c80d16b779c740e1d` 和 `0970cc70aec3cef2d30ac4f25be6d5f148156907c19f497b50f2f686d8a5ab0f`。无专有材料持有项。

## 10. 待澄清事项

无待澄清事项。
